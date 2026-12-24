//! The syntax tree before it becomes Python objects.

use std::collections::HashMap;
use std::hash::Hash;

use crate::stop::{Found, Stop};

macro_rules! names {
    ($(#[$note:meta])* $name:ident { $($variant:ident = $text:literal),* $(,)? }) => {
        $(#[$note])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),* }

        impl $name {
            pub const NAMES: &[&str] = &[$($text),*];
        }
    };
}

names! {
    /// The attributes of nodes, apart from `coord`.
    Field {
        Align = "align", Alignment = "alignment", Args = "args", Arguments = "arguments",
        Associations = "associations", Attributes = "attributes", Bitsize = "bitsize", BlockItems = "block_items",
        Body = "body", Cond = "cond", Decl = "decl", Declname = "declname", Decls = "decls", Dim = "dim",
        DimQuals = "dim_quals", Enumerators = "enumerators", Expr = "expr", Exprs = "exprs", Ext = "ext",
        Member = "field", Funcspec = "funcspec", Iffalse = "iffalse", Iftrue = "iftrue", Init = "init",
        Left = "left", Lvalue = "lvalue", Message = "message", Name = "name", Names = "names", Next = "next",
        Op = "op", ParamDecls = "param_decls", Params = "params", Quals = "quals", Right = "right",
        Rvalue = "rvalue", Signedness = "signedness", Stmt = "stmt", Stmts = "stmts", Storage = "storage",
        String = "string", Subscript = "subscript", ToType = "to_type", Type = "type",
        UnderlyingType = "underlying_type", Value = "value", Values = "values", Width = "width",
    }
}

macro_rules! classes {
    ($($class:ident: $($field:ident)*;)*) => {
        /// The classes of `c_ast.py` that this port knows.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Class { $($class),* }

        impl Class {
            pub const ALL: &[Self] = &[$(Self::$class),*];

            pub fn name(self) -> &'static str {
                match self { $(Self::$class => stringify!($class)),* }
            }

            /// The attributes of its nodes, apart from `coord`.
            pub fn fields(self) -> &'static [Field] {
                match self { $(Self::$class => &[$(Field::$field),*]),* }
            }
        }
    };
}

classes! {
    ArrayDecl: Type Dim DimQuals Attributes;
    ArrayDesignator: Expr;
    ArrayRef: Name Subscript;
    Assignment: Op Lvalue Rvalue;
    Alignas: Alignment;
    BinaryOp: Op Left Right;
    BitIntType: Width Signedness;
    Break: ;
    Case: Expr Stmts Attributes;
    Cast: ToType Expr;
    Compound: BlockItems;
    CompoundLiteral: Type Init Storage;
    Constant: Type Value;
    Continue: ;
    Decl: Name Quals Align Storage Funcspec Type Init Bitsize Attributes;
    DeclList: Decls;
    Default: Stmts Attributes;
    DoWhile: Cond Stmt;
    EllipsisParam: ;
    EmptyStatement: ;
    Enum: Name Values UnderlyingType Attributes;
    Enumerator: Name Value Attributes;
    EnumeratorList: Enumerators;
    ExprList: Exprs;
    FileAST: Ext;
    For: Init Cond Next Stmt;
    FuncCall: Name Args;
    FuncDecl: Args Type Attributes;
    FuncDef: Decl ParamDecls Body;
    GenericAssociation: Type Expr;
    GenericSelection: Expr Associations;
    Goto: Name;
    ID: Name;
    IdentifierType: Names;
    If: Cond Iftrue Iffalse;
    InferredType: ;
    InitList: Exprs;
    Label: Name Stmt Attributes;
    NamedInitializer: Name Expr;
    ParamList: Params;
    PtrDecl: Quals Type Attributes;
    Return: Expr;
    StaticAssert: Cond Message;
    Struct: Name Decls Attributes;
    StructRef: Name Type Member;
    Switch: Cond Stmt;
    TernaryOp: Cond Iftrue Iffalse;
    TypeDecl: Declname Quals Align Type Attributes;
    Typedef: Name Quals Storage Type Attributes;
    Typename: Name Quals Align Type Attributes;
    TypeOf: Op Expr;
    UnaryOp: Op Expr;
    Union: Name Decls Attributes;
    While: Cond Stmt;
    Pragma: String;
}

impl Class {
    /// Whether it is a part of a declarator.
    pub fn is_declarator(self) -> bool {
        matches!(
            self,
            Self::TypeDecl | Self::PtrDecl | Self::ArrayDecl | Self::FuncDecl
        )
    }
}

/// The number of a node, a list or a place in a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ListId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlaceId(pub usize);

/// What an attribute or a list has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value<'s> {
    None,
    Node(NodeId),
    List(ListId),
    Text(&'s str),
    /// A text that is not in the source, by its number.
    Made(usize),
}

impl From<Option<NodeId>> for Value<'_> {
    fn from(node: Option<NodeId>) -> Self {
        node.map_or(Self::None, Self::Node)
    }
}

/// Where something is in the source.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub file: usize,
    pub line: i64,
    pub column: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub class: Class,
    pub place: Option<PlaceId>,
    /// Where its values start.
    start: usize,
}

/// More nodes than this are not copied: Python could reach its limit.
const LARGEST_COPY: usize = 100;

/// Nodes, lists and places. They have numbers because one can be used in several places, as in Python.
#[derive(Debug, Default)]
pub struct Tree<'s> {
    nodes: Vec<Node>,
    values: Vec<Value<'s>>,
    lists: Vec<Vec<Value<'s>>>,
    places: Vec<Place>,
    made: Vec<String>,
}

impl<'s> Tree<'s> {
    /// Adds a node. The values are in the order of the fields of its class.
    pub fn node(&mut self, class: Class, place: Option<PlaceId>, values: &[Value<'s>]) -> NodeId {
        debug_assert_eq!(class.fields().len(), values.len());
        let start = self.values.len();
        self.values.extend_from_slice(values);
        self.nodes.push(Node {
            class,
            place,
            start,
        });
        NodeId(self.nodes.len() - 1)
    }

    pub fn list(&mut self, items: Vec<Value<'s>>) -> ListId {
        self.lists.push(items);
        ListId(self.lists.len() - 1)
    }

    /// A new empty list as a value.
    pub fn empty(&mut self) -> Value<'s> {
        Value::List(self.list(Vec::new()))
    }

    pub fn place(&mut self, place: Place) -> PlaceId {
        self.places.push(place);
        PlaceId(self.places.len() - 1)
    }

    /// How many nodes, lists and places there are.
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.nodes.len(), self.lists.len(), self.places.len())
    }

    pub fn text(&mut self, text: String) -> Value<'s> {
        self.made.push(text);
        Value::Made(self.made.len() - 1)
    }

    pub fn made(&self, id: usize) -> Found<&str> {
        self.made.get(id).map(String::as_str).ok_or(Stop::NotMine)
    }

    pub fn at(&self, id: PlaceId) -> Found<Place> {
        self.places.get(id.0).copied().ok_or(Stop::NotMine)
    }

    pub fn look(&self, id: NodeId) -> Found<Node> {
        self.nodes.get(id.0).copied().ok_or(Stop::NotMine)
    }

    pub fn class(&self, id: NodeId) -> Found<Class> {
        Ok(self.look(id)?.class)
    }

    pub fn place_of(&self, id: NodeId) -> Found<Option<PlaceId>> {
        Ok(self.look(id)?.place)
    }

    /// The values of a node, in the order of its fields.
    pub fn values(&self, node: Node) -> Found<&[Value<'s>]> {
        let end = node.start + node.class.fields().len();
        self.values.get(node.start..end).ok_or(Stop::NotMine)
    }

    fn slot(&self, id: NodeId, field: Field) -> Found<usize> {
        let node = self.look(id)?;
        let at = node.class.fields().iter().position(|own| *own == field);
        Ok(node.start + at.ok_or(Stop::NotMine)?)
    }

    pub fn get(&self, id: NodeId, field: Field) -> Found<Value<'s>> {
        let slot = self.slot(id, field)?;
        self.values.get(slot).copied().ok_or(Stop::NotMine)
    }

    pub fn set(&mut self, id: NodeId, field: Field, value: Value<'s>) -> Found<()> {
        let slot = self.slot(id, field)?;
        *self.values.get_mut(slot).ok_or(Stop::NotMine)? = value;
        Ok(())
    }

    pub fn set_place(&mut self, id: NodeId, place: Option<PlaceId>) -> Found<()> {
        self.nodes.get_mut(id.0).ok_or(Stop::NotMine)?.place = place;
        Ok(())
    }

    /// The node that an attribute has. Anything else is an error in the source.
    pub fn child(&self, id: NodeId, field: Field) -> Found<NodeId> {
        match self.get(id, field)? {
            Value::Node(child) => Ok(child),
            _ => Err(Stop::NotMine),
        }
    }

    /// The list that an attribute has.
    pub fn list_of(&self, id: NodeId, field: Field) -> Found<ListId> {
        match self.get(id, field)? {
            Value::List(list) => Ok(list),
            _ => Err(Stop::NotMine),
        }
    }

    pub fn items(&self, id: ListId) -> Found<&Vec<Value<'s>>> {
        self.lists.get(id.0).ok_or(Stop::NotMine)
    }

    pub fn items_mut(&mut self, id: ListId) -> Found<&mut Vec<Value<'s>>> {
        self.lists.get_mut(id.0).ok_or(Stop::NotMine)
    }

    /// A new list with the same items.
    pub fn same_items(&mut self, id: ListId) -> Found<ListId> {
        let items = self.items(id)?.clone();
        Ok(self.list(items))
    }

    /// The name if a node is a type with only this name.
    pub fn only_name(&self, id: NodeId) -> Found<Option<&'s str>> {
        if self.class(id)? != Class::IdentifierType {
            return Ok(None);
        }
        Ok(match self.items(self.list_of(id, Field::Names)?)?[..] {
            [Value::Text(name)] => Some(name),
            _ => None,
        })
    }

    /// Follows `type` to the `TypeDecl` at the end of a declarator.
    pub fn innermost(&self, mut id: NodeId) -> Found<NodeId> {
        while self.class(id)? != Class::TypeDecl {
            id = self.child(id, Field::Type)?;
        }
        Ok(id)
    }

    /// `copy.deepcopy`.
    pub fn copy(&mut self, root: NodeId) -> Found<NodeId> {
        let mut copies = Copies::default();
        let made = copies.node(self, root)?;
        while let Some(id) = copies.open.pop() {
            let node = self.look(id)?;
            for at in node.start..node.start + node.class.fields().len() {
                let value = self.values.get(at).copied().ok_or(Stop::NotMine)?;
                let value = copies.value(self, value)?;
                *self.values.get_mut(at).ok_or(Stop::NotMine)? = value;
            }
        }
        Ok(made)
    }
}

/// What `Tree::copy` has copied so far.
#[derive(Default)]
struct Copies {
    nodes: HashMap<NodeId, NodeId>,
    lists: HashMap<ListId, ListId>,
    places: HashMap<PlaceId, PlaceId>,
    /// Copies that still have the values of the original node.
    open: Vec<NodeId>,
}

/// The copy of something, made if there is none.
fn once<T: Copy + Eq + Hash>(
    known: &mut HashMap<T, T>,
    id: T,
    make: impl FnOnce() -> Found<T>,
) -> Found<(T, bool)> {
    if let Some(copy) = known.get(&id) {
        return Ok((*copy, false));
    }
    let copy = make()?;
    known.insert(id, copy);
    Ok((copy, true))
}

impl Copies {
    fn node(&mut self, tree: &mut Tree<'_>, id: NodeId) -> Found<NodeId> {
        if self.nodes.len() > LARGEST_COPY {
            return Err(Stop::NotMine);
        }
        let node = tree.look(id)?;
        let place = match node.place {
            Some(place) => {
                let make = || Ok(tree.place(tree.at(place)?));
                Some(once(&mut self.places, place, make)?.0)
            }
            None => None,
        };
        let make = || {
            let values = tree.values(node)?.to_vec();
            Ok(tree.node(node.class, place, &values))
        };
        let (copy, is_new) = once(&mut self.nodes, id, make)?;
        if is_new {
            self.open.push(copy);
        }
        Ok(copy)
    }

    fn value<'s>(&mut self, tree: &mut Tree<'s>, value: Value<'s>) -> Found<Value<'s>> {
        Ok(match value {
            Value::Node(id) => Value::Node(self.node(tree, id)?),
            Value::List(id) => {
                let (copy, is_new) = once(&mut self.lists, id, || tree.same_items(id))?;
                if is_new {
                    for at in 0..tree.items(copy)?.len() {
                        let item = tree.items(copy)?.get(at).copied();
                        let item = self.value(tree, item.ok_or(Stop::NotMine)?)?;
                        *tree.items_mut(copy)?.get_mut(at).ok_or(Stop::NotMine)? = item;
                    }
                }
                Value::List(copy)
            }
            other => other,
        })
    }
}
