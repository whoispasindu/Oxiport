//! Read existing characters and rebuild the public layout tree.
use crate::layout::{Letter, Line, Params, Plan, Rect};
use crate::library::rect;
use crate::render::geometry::{number, tuple};
use crate::stop::{Found, Stop, Watch};
use pyo3::types::{PyDict, PyList, PyString};
use pyo3::{intern, prelude::*};

fn read<'py>(obj: &Bound<'py, PyAny>, class: &Bound<'_, PyAny>) -> Found<Letter> {
    let py = obj.py();
    if !obj.get_type().is(class) {
        return Err(Stop::NotMine);
    }
    let d = obj
        .getattr(intern!(py, "__dict__"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if d.len() != 15 {
        return Err(Stop::NotMine);
    }
    let get = |key: &Bound<'py, PyString>| d.get_item(key)?.ok_or(Stop::NotMine);
    let bbox = tuple(&get(intern!(py, "bbox"))?, 4)?;
    let coord = |key: &Bound<'py, PyString>, i: usize| {
        let value = get(key)?;
        if !bbox.get_item(i)?.is(&value) {
            return Err(Stop::NotMine);
        }
        number(&value)
    };
    let r = Rect {
        x: coord(intern!(py, "x0"), 0)?,
        y: coord(intern!(py, "y0"), 1)?,
        r: coord(intern!(py, "x1"), 2)?,
        t: coord(intern!(py, "y1"), 3)?,
    }
    .check()?;
    if number(&get(intern!(py, "width"))?)?.to_bits() != r.width().to_bits()
        || number(&get(intern!(py, "height"))?)?.to_bits() != r.height().to_bits()
    {
        return Err(Stop::NotMine);
    }
    let s = get(intern!(py, "_text"))?
        .cast_into_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    Ok(Letter::new(r, &s.to_cow().map_err(|_| Stop::NotMine)?))
}

struct Builder<'py> {
    module: Bound<'py, PyAny>,
    chars: Bound<'py, PyList>,
    margin: Bound<'py, PyAny>,
    anno: Bound<'py, PyAny>,
}

impl<'py> Builder<'py> {
    fn line(&self, line: &Line, w: &mut Watch) -> Found<Bound<'py, PyAny>> {
        let name = if line.vertical {
            "LTTextLineVertical"
        } else {
            "LTTextLineHorizontal"
        };
        let obj = self.module.getattr(name)?.call1((&self.margin,))?;
        let contents = PyList::empty(obj.py());
        for item in &line.items {
            w.step()?;
            match item {
                Some(i) => contents.append(self.chars.get_item(*i)?)?,
                None => contents.append(self.anno.call1((" ",))?)?,
            }
        }
        let last = contents.get_item(contents.len().checked_sub(1).ok_or(Stop::NotMine)?)?;
        if line.vertical {
            obj.setattr("_y0", last.getattr("y0")?)?
        } else {
            obj.setattr("_x1", last.getattr("x1")?)?
        }
        contents.append(self.anno.call1(("\n",))?)?;
        obj.setattr("_objs", contents)?;
        let [x, y, r, t] = line.edges;
        let bbox = (
            self.chars.get_item(x)?.getattr("x0")?,
            self.chars.get_item(y)?.getattr("y0")?,
            self.chars.get_item(r)?.getattr("x1")?,
            self.chars.get_item(t)?.getattr("y1")?,
        );
        obj.call_method1("set_bbox", (bbox,))?;
        Ok(obj)
    }

    fn build(&self, plan: &Plan, flow: bool, w: &mut Watch) -> Found<Bound<'py, PyAny>> {
        let py = self.chars.py();
        let lines = PyList::empty(py);
        for line in &plan.lines {
            w.step()?;
            lines.append(self.line(line, w)?)?;
        }
        let nodes = PyList::empty(py);
        for node in &plan.nodes {
            w.step()?;
            let source = if node.depth == 0 { &lines } else { &nodes };
            let children = select(source, &node.children, w)?;
            let obj = if node.depth == 0 {
                let class = if node.vertical {
                    "LTTextBoxVertical"
                } else {
                    "LTTextBoxHorizontal"
                };
                let obj = self.module.getattr(class)?.call0()?;
                obj.setattr("_objs", children)?;
                let [x, y, r, t] = node.edges.ok_or(Stop::NotMine)?;
                let bbox = (
                    lines.get_item(x)?.getattr("x0")?,
                    lines.get_item(y)?.getattr("y0")?,
                    lines.get_item(r)?.getattr("x1")?,
                    lines.get_item(t)?.getattr("y1")?,
                );
                obj.call_method1("set_bbox", (bbox,))?;
                obj
            } else {
                let class = if node.vertical {
                    "LTTextGroupTBRL"
                } else {
                    "LTTextGroupLRTB"
                };
                let obj = self.module.getattr(class)?.call1((children,))?;
                if node.reverse {
                    obj.getattr("_objs")?.call_method0("reverse")?;
                }
                obj
            };
            nodes.append(obj)?;
        }
        Self::ordered(plan, flow, w, &nodes, &lines)
    }

    fn ordered(
        plan: &Plan,
        flow: bool,
        w: &mut Watch,
        nodes: &Bound<'py, PyList>,
        lines: &Bound<'py, PyList>,
    ) -> Found<Bound<'py, PyAny>> {
        let py = nodes.py();
        let boxes = select(nodes, &plan.order, w)?;
        if flow {
            for (i, b) in boxes.iter().enumerate() {
                w.step()?;
                b.setattr("index", i)?;
            }
        }
        let groups = select(nodes, &plan.roots, w)?;
        let empty = select(lines, &plan.empties, w)?;
        Ok((boxes, groups, empty).into_pyobject(py)?.into_any())
    }
}

fn select<'py>(
    items: &Bound<'py, PyList>,
    indices: &[usize],
    w: &mut Watch,
) -> Found<Bound<'py, PyList>> {
    let out = PyList::empty(items.py());
    for &i in indices {
        w.step()?;
        out.append(items.get_item(i)?)?;
    }
    Ok(out)
}

pub fn analyze<'py>(
    module: Bound<'py, PyAny>,
    chars: Bound<'py, PyList>,
    page: Bound<'py, PyAny>,
    params: Bound<'py, PyAny>,
) -> Found<Bound<'py, PyAny>> {
    let py = chars.py();
    let class = module.getattr("LTChar")?;
    let p = Params::read(&params)?;
    let page = rect(&page)?;
    let mut watch = Watch::default();
    let mut letters = Vec::with_capacity(chars.len());
    for item in chars.iter() {
        watch.step()?;
        letters.push(read(&item, &class)?);
    }
    let plan = py.detach(|| crate::layout::analyze(&letters, page, p))?;
    Builder {
        anno: module.getattr("LTAnno")?,
        module,
        chars,
        margin: params.getattr("word_margin")?,
    }
    .build(&plan, p.flow.is_some(), &mut watch)
}
