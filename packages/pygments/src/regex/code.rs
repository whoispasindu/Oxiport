//! Turns a pattern into steps for the matcher.

use super::bytes::{Dispatch, FirstBytes};
use super::first::first_bytes;
use super::node::{At, Look, Node, Pattern, Repeat};
use super::set::Set;

/// Longer programs are left to `re`.
const MOST_STEPS: usize = 20_000;

/// How many bytes of a text count as one step.
const BYTES_PER_STEP: usize = 64;

/// A pattern that is ready to run.
pub struct Program {
    pub steps: Vec<Step>,
    pub groups: usize,
    /// How many positions a match has to remember.
    pub slots: usize,
}

/// One step of a program. After most of them, the next one follows.
pub enum Step {
    Byte(u8),
    Text(Box<str>),
    Set(Set),
    /// Many characters of one set.
    Many(Box<Many>),
    /// Try the steps with these numbers, one after another.
    Try(Box<Dispatch>),
    Jump(usize),
    /// Remember the position in a slot.
    Save(usize),
    /// Go to another step if the position is still the one in the slot.
    Unmoved {
        slot: usize,
        end: usize,
    },
    Same(usize),
    /// Like `Same`, but in upper or lower case.
    SameLetters(usize),
    At(At),
    /// The steps up to `end` have to match, or not.
    Look {
        negate: bool,
        back: usize,
        end: usize,
    },
    Done,
}

/// Many characters of one set.
pub struct Many {
    pub set: Set,
    pub min: usize,
    pub max: usize,
    pub lazy: bool,
    /// What can follow.
    pub after: FirstBytes,
    /// Whether giving back characters never helps.
    pub is_final: bool,
}

impl Program {
    /// Prepare a pattern, or return None if it is too long.
    pub fn new(pattern: &Pattern) -> Option<Self> {
        let mut builder = Builder {
            steps: Vec::new(),
            bytes: 0,
            slots: pattern.groups * 2 + 2,
        };
        builder.add(&pattern.root, FirstBytes::ANY)?;
        builder.steps.push(Step::Done);
        Some(Self {
            steps: builder.steps,
            slots: builder.slots,
            groups: pattern.groups,
        })
    }
}

struct Builder {
    steps: Vec<Step>,
    /// The length of all texts.
    bytes: usize,
    slots: usize,
}

impl Builder {
    fn add(&mut self, node: &Node, after: FirstBytes) -> Option<()> {
        if self.steps.len() + self.bytes / BYTES_PER_STEP > MOST_STEPS {
            return None;
        }
        match node {
            Node::Char(ch) => self.add_text(&mut String::from(*ch)),
            Node::Set(set) => self.steps.push(Step::Set(set.clone())),
            Node::Join(nodes) => self.add_join(nodes, after)?,
            Node::Either(nodes) => self.add_either(nodes, after)?,
            Node::Repeat(repeat) => self.add_repeat(repeat, after)?,
            Node::Group(number, node) => {
                self.steps.push(Step::Save(number * 2));
                self.add(node, after)?;
                self.steps.push(Step::Save(number * 2 + 1));
            }
            Node::Same { group, any_case } => self.steps.push(if *any_case {
                Step::SameLetters(*group)
            } else {
                Step::Same(*group)
            }),
            Node::Look(look) => self.add_look(look)?,
            Node::At(at) => self.steps.push(Step::At(*at)),
        }
        Some(())
    }

    fn add_join(&mut self, nodes: &[Node], after: FirstBytes) -> Option<()> {
        let mut afters = vec![after];
        for node in nodes.iter().skip(1).rev() {
            afters.push(first_bytes(node, *afters.last()?));
        }
        let mut text = String::new();
        for node in nodes {
            let after = afters.pop()?;
            if let Node::Char(ch) = node {
                text.push(*ch);
            } else {
                self.add_text(&mut text);
                self.add(node, after)?;
            }
        }
        self.add_text(&mut text);
        Some(())
    }

    /// Add the text, if there is any, and clear it.
    fn add_text(&mut self, text: &mut String) {
        self.bytes += text.len();
        match text.as_bytes() {
            [] => {}
            [byte] => self.steps.push(Step::Byte(*byte)),
            _ => self.steps.push(Step::Text(text.as_str().into())),
        }
        text.clear();
    }

    fn add_either(&mut self, nodes: &[Node], after: FirstBytes) -> Option<()> {
        let start = self.reserve();
        let mut choices = Vec::new();
        let mut jumps = Vec::new();
        for node in nodes {
            choices.push((first_bytes(node, after), self.number()?));
            self.add(node, after)?;
            jumps.push(self.reserve());
        }
        let end = self.steps.len();
        for jump in jumps {
            *self.steps.get_mut(jump)? = Step::Jump(end);
        }
        *self.steps.get_mut(start)? = Step::Try(Box::new(Dispatch::new(choices)));
        Some(())
    }

    fn add_repeat(&mut self, repeat: &Repeat, after: FirstBytes) -> Option<()> {
        if let Some(set) = single(&repeat.node) {
            self.steps.push(Step::Many(Box::new(Many {
                is_final: set.first_bytes().and(after).is_empty(),
                set,
                min: repeat.min,
                max: repeat.max.unwrap_or(usize::MAX),
                lazy: repeat.lazy,
                after,
            })));
            return Some(());
        }
        let again = first_bytes(&repeat.node, after).or(after);
        for _ in 0..repeat.min {
            self.add(&repeat.node, again)?;
        }
        let mut starts = Vec::new();
        match repeat.max {
            None => starts.push(self.add_loop(&repeat.node, again)?),
            Some(max) => {
                for _ in repeat.min..max {
                    starts.push(self.reserve());
                    self.add(&repeat.node, again)?;
                }
            }
        }
        for start in starts {
            self.finish_choice(repeat, after, again, start)?;
        }
        Some(())
    }

    /// Add a part that starts again after its end. Return the place for the choice to leave it.
    fn add_loop(&mut self, node: &Node, again: FirstBytes) -> Option<usize> {
        let start = self.reserve();
        if !node.can_be_empty() {
            self.add(node, again)?;
            self.steps.push(Step::Jump(start));
            return Some(start);
        }
        let slot = self.slots;
        self.slots += 1;
        self.steps.push(Step::Save(slot));
        self.add(node, again)?;
        let check = self.reserve();
        self.steps.push(Step::Jump(start));
        let end = self.steps.len();
        *self.steps.get_mut(check)? = Step::Unmoved { slot, end };
        Some(start)
    }

    /// Fill in the choice between one more round and going on, now that the end is known.
    fn finish_choice(
        &mut self,
        repeat: &Repeat,
        after: FirstBytes,
        again: FirstBytes,
        start: usize,
    ) -> Option<()> {
        let first = first_bytes(&repeat.node, again);
        let round = (first, u32::try_from(start + 1).ok()?);
        let end = (after, self.number()?);
        let choices = if repeat.lazy {
            vec![end, round]
        } else {
            vec![round, end]
        };
        *self.steps.get_mut(start)? = Step::Try(Box::new(Dispatch::new(choices)));
        Some(())
    }

    fn add_look(&mut self, look: &Look) -> Option<()> {
        let start = self.reserve();
        self.add(&look.node, FirstBytes::ANY)?;
        self.steps.push(Step::Done);
        *self.steps.get_mut(start)? = Step::Look {
            negate: look.negate,
            back: look.back,
            end: self.steps.len(),
        };
        Some(())
    }

    /// Leave room for a step that needs to know what comes later.
    fn reserve(&mut self) -> usize {
        self.steps.push(Step::Done);
        self.steps.len() - 1
    }

    fn number(&self) -> Option<u32> {
        u32::try_from(self.steps.len()).ok()
    }
}

/// The set of a part that is always one character.
fn single(node: &Node) -> Option<Set> {
    match node {
        Node::Set(set) => Some(set.clone()),
        Node::Char(ch) if ch.is_ascii() => Some(Set::one(*ch)),
        _ => None,
    }
}
