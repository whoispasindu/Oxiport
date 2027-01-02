//! Executable definitions and selection sets.

use super::{Absent, Field, Found, Kind, Many, NotMine, Parser};

impl Parser<'_> {
    pub(super) fn executable(&mut self, start: usize, desc: Field) -> Found<Field> {
        if self.at("{") {
            if !desc.absent() {
                return Err(NotMine);
            }
            let set = self.selection_set()?;
            return Ok(self.node(
                Kind::OperationDefinition,
                start,
                vec![set, desc, Absent, Absent, Absent, Field::Operation("query")],
            ));
        }
        let (kind, name, vars, last) = if self.keyword("fragment")? {
            if self.word()? == "on" {
                return Err(NotMine);
            }
            let name = self.name()?;
            let vars = if self.options.fragments {
                self.variables()?
            } else {
                Many(Vec::new())
            };
            if !self.keyword("on")? {
                return Err(NotMine);
            }
            (Kind::FragmentDefinition, name, vars, self.named_type()?)
        } else {
            let op = self.operation()?;
            let name = if self.at("Name") {
                self.name()?
            } else {
                Absent
            };
            (Kind::OperationDefinition, name, self.variables()?, op)
        };
        let directives = self.directives(false)?;
        let set = self.selection_set()?;
        Ok(self.node(kind, start, vec![set, desc, name, vars, directives, last]))
    }

    fn variables(&mut self) -> Found<Field> {
        self.optional("(", ")", |p| {
            let start = p.pos;
            let desc = p.description()?;
            let var = p.variable()?;
            p.require(":")?;
            let ty = p.type_ref()?;
            let default = p.default_value()?;
            let directives = p.directives(true)?;
            Ok(p.node(
                Kind::VariableDefinition,
                start,
                vec![desc, var, ty, default, directives],
            ))
        })
    }

    fn selection_set(&mut self) -> Found<Field> {
        self.nested(|p| {
            let start = p.pos;
            let selections = p.group("{", "}", p.options.empty, Self::selection)?;
            Ok(p.node(Kind::SelectionSet, start, vec![selections]))
        })
    }

    fn selection(&mut self) -> Found<Field> {
        let start = self.pos;
        if self.eat("...")? {
            return self.fragment(start);
        }
        let first = self.name()?;
        let (alias, name) = if self.eat(":")? {
            (first, self.name()?)
        } else {
            (Absent, first)
        };
        let args = self.arguments(Kind::Argument, false)?;
        let directives = self.directives(false)?;
        let set = if self.at("{") {
            self.selection_set()?
        } else {
            Absent
        };
        Ok(self.node(Kind::Field, start, vec![directives, name, alias, args, set]))
    }

    fn fragment(&mut self, start: usize) -> Found<Field> {
        let on = self.keyword("on")?;
        if !on && self.at("Name") {
            let name = self.name()?;
            let args = if self.options.fragments {
                self.arguments(Kind::FragmentArgument, false)?
            } else {
                Absent
            };
            let directives = self.directives(false)?;
            return Ok(self.node(Kind::FragmentSpread, start, vec![directives, name, args]));
        }
        let ty = if on { self.named_type()? } else { Absent };
        let directives = self.directives(false)?;
        let set = self.selection_set()?;
        Ok(self.node(Kind::InlineFragment, start, vec![directives, set, ty]))
    }
}
