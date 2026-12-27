//! Shared patch parser for the text and iterator entry points.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::headers::{self, Header};
use crate::hunks::{self, Kind, Numbers};
use crate::objects::{Classes, append, list};
use crate::read::{Input, Line, long};
use crate::stop::{Found, Stop, Watch};

#[derive(Default)]
struct State<'py> {
    file: Option<Bound<'py, PyAny>>,
    info: Option<Bound<'py, PyAny>>,
    source: Option<Bound<'py, PyString>>,
    stamp: Option<Bound<'py, PyString>>,
}

impl<'py> State<'py> {
    fn add_file(
        &mut self,
        classes: &Classes,
        patch: &Bound<'py, PyList>,
        no: usize,
        target: Bound<'py, PyString>,
        stamp: Option<Bound<'py, PyString>>,
        binary: bool,
    ) -> Found<()> {
        let source = self.source.as_ref().ok_or(Stop::NotMine)?;
        let file = classes.file.bind(patch.py()).call1((
            &self.info,
            source,
            target,
            if binary { None } else { self.stamp.as_ref() },
            stamp,
            binary,
            None::<i32>,
            None::<i32>,
            no,
        ))?;
        patch.append(&file)?;
        self.file = Some(file);
        Ok(())
    }

    fn git(
        &mut self,
        classes: &Classes,
        patch: &Bound<'py, PyList>,
        line: &Line<'_, 'py>,
        text: &str,
        source: &str,
        target: &str,
    ) -> Found<()> {
        let py = patch.py();
        let info = classes.info.bind(py).call0()?;
        self.info = Some(info.clone());
        self.source = Some(line.capture(text, source));
        let stamp = self.stamp.take();
        self.add_file(
            classes,
            patch,
            line.no,
            line.capture(text, target),
            None,
            false,
        )?;
        self.stamp = stamp;
        append(&info, line.capture(text, text).into_any())?;
        Ok(())
    }

    fn target(
        &mut self,
        classes: &Classes,
        patch: &Bound<'py, PyList>,
        line: &Line<'_, 'py>,
        target: Bound<'py, PyString>,
        stamp: Option<Bound<'py, PyString>>,
    ) -> Found<()> {
        if let Some(file) = &self.file {
            let py = patch.py();
            if !file
                .getattr(pyo3::intern!(py, "target_file"))?
                .eq(&target)?
            {
                return Err(Stop::NotMine);
            }
            file.setattr(pyo3::intern!(py, "target_timestamp"), stamp)?;
        } else {
            self.add_file(classes, patch, line.no, target, stamp, false)?;
            self.info = None;
            self.source = None;
            self.stamp = None;
        }
        Ok(())
    }

    fn modes(
        &self,
        classes: &Classes,
        header: Header<'_>,
        value: Bound<'py, PyString>,
    ) -> Found<()> {
        let file = self.file.as_ref().ok_or(Stop::NotMine)?;
        let py = file.py();
        let source = pyo3::intern!(py, "source_mode");
        let target = pyo3::intern!(py, "target_mode");
        match header {
            Header::NewFile(_) => {
                file.setattr(pyo3::intern!(py, "source_file"), &classes.dev_null)?;
                file.setattr(target, value)?;
            }
            Header::DeletedFile(_) => {
                file.setattr(pyo3::intern!(py, "target_file"), &classes.dev_null)?;
                file.setattr(source, value)?;
            }
            Header::SourceMode(_) => file.setattr(source, value)?,
            Header::TargetMode(_) => file.setattr(target, value)?,
            Header::IndexMode(_) => {
                if file.getattr(source)?.is_none() {
                    file.setattr(source, &value)?;
                }
                if file.getattr(target)?.is_none() {
                    file.setattr(target, value)?;
                }
            }
            _ => return Err(Stop::NotMine),
        }
        Ok(())
    }

    fn extra(&self, classes: &Classes, kind: Kind, value: &str) -> Found<()> {
        let file = self.file.as_ref().ok_or(Stop::NotMine)?;
        let files = list(file)?;
        let last = files.len().checked_sub(1).ok_or(Stop::NotMine)?;
        let py = file.py();
        let item = classes.line(py, kind, PyString::new(py, value), Numbers::default(), None)?;
        append(&files.get_item(last)?, item)?;
        Ok(())
    }

    fn header(
        &mut self,
        classes: &Classes,
        patch: &Bound<'py, PyList>,
        header: Header<'_>,
        line: &Line<'_, 'py>,
        text: &str,
    ) -> Found<()> {
        let py = patch.py();
        match header {
            Header::Git(source, target) => self.git(classes, patch, line, text, source, target)?,
            Header::NewFile(value)
            | Header::DeletedFile(value)
            | Header::SourceMode(value)
            | Header::TargetMode(value)
            | Header::IndexMode(value) => {
                let info = self.info.as_ref().ok_or(Stop::NotMine)?;
                self.modes(classes, header, line.capture(text, value))?;
                append(info, line.capture(text, text).into_any())?;
            }
            Header::Source(source, stamp) => {
                self.source = Some(line.capture(text, source));
                self.stamp = stamp.map(|stamp| line.capture(text, stamp));
                if self.info.is_none() {
                    self.file = None;
                } else if let Some(file) = &self.file {
                    file.setattr(pyo3::intern!(py, "source_timestamp"), &self.stamp)?;
                }
            }
            Header::Target(target, stamp) => self.target(
                classes,
                patch,
                line,
                line.capture(text, target),
                stamp.map(|stamp| line.capture(text, stamp)),
            )?,
            Header::Marker => self.extra(classes, Kind::Marker, " No newline at end of file\n")?,
            Header::Empty
                if self
                    .file
                    .as_ref()
                    .is_some_and(|file| list(file).is_ok_and(|file| !file.is_empty())) =>
            {
                self.extra(classes, Kind::Empty, "\n")?;
            }
            _ => self.other(classes, patch, header, line, text)?,
        }
        Ok(())
    }

    fn other(
        &mut self,
        classes: &Classes,
        patch: &Bound<'py, PyList>,
        header: Header<'_>,
        line: &Line<'_, 'py>,
        text: &str,
    ) -> Found<()> {
        let py = patch.py();
        if self.info.is_none() {
            self.file = None;
            self.info = Some(classes.info.bind(py).call0()?);
        }
        let info = self.info.as_ref().ok_or(Stop::NotMine)?;
        match header {
            Header::Binary(source, target) => {
                let source = line.capture(text, source);
                let target =
                    target.map_or_else(|| source.clone(), |value| line.capture(text, value));
                self.source = Some(source);
                append(info, line.capture(text, text).into_any())?;
                if self.file.is_none() {
                    self.add_file(classes, patch, line.no, target, None, true)?;
                } else if let Some(file) = &self.file {
                    file.setattr(pyo3::intern!(py, "is_binary_file"), true)?;
                }
            }
            Header::GitBinary => {
                let file = self.file.as_ref().ok_or(Stop::NotMine)?;
                file.setattr(pyo3::intern!(py, "is_binary_file"), true)?;
            }
            _ => {
                append(info, line.capture(text, text).into_any())?;
                return Ok(());
            }
        }
        self.info = None;
        self.file = None;
        Ok(())
    }
}

pub fn run<'py>(
    classes: &Classes,
    patch: &Bound<'py, PyList>,
    input: &mut Input<'_, 'py>,
    metadata: bool,
) -> Found<()> {
    let py = patch.py();
    let mut state = State::default();
    let mut watch = Watch::default();
    while let Some(line) = input.next(&mut watch)? {
        let text = line.text()?;
        let git = state.file.is_some() && state.info.is_some();
        let header = long(py, text.len(), || headers::read(&text, git))?;
        if let Header::Hunk(range) = header {
            state.info = None;
            let file = state.file.as_ref().ok_or(Stop::NotMine)?;
            append(
                file,
                hunks::parse(classes, py, range, input, metadata, &mut watch)?,
            )?;
        } else {
            state.header(classes, patch, header, &line, &text)?;
        }
    }
    Ok(())
}
