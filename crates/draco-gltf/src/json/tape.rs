//! Flat, read-only form of a JSON document.
//!
//! A [`Tape`] holds every value of a document as one fixed-size node in a
//! single vector, in document order, with string and number lexemes left in
//! one text buffer that starts with the source itself. Parsing allocates a
//! handful of growing buffers instead of one heap block per key, string,
//! number and container, and dropping frees those few buffers instead of
//! walking a tree. The tree form, [`Value`], is built from a tape only when a
//! caller asks for it or edits the document.

use std::collections::HashMap;
use std::fmt;
use std::mem;
use std::slice;
use std::sync::OnceLock;

use super::{write_string, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Kind {
    Null,
    False,
    True,
    Number,
    /// A string with nothing in it to escape -- copied from the source with no
    /// escape there, or laid out from a tree without a quote, a backslash or a
    /// control character -- so its text is also its serialization.
    Raw,
    /// A string held decoded, which has to be escaped again to be written.
    Text,
    Array,
    Object,
}

/// One value. Scalars: `a..b` is the lexeme's span in the text buffer.
/// Arrays: `a` is where the array's entry in the slot table starts -- its
/// length, then the node index of each item -- so an item is reached in one
/// step. Objects: `a` is the member count, and each member is a key node
/// followed by its value. For both containers `b` is the index one past the
/// subtree.
///
/// A key's `next` is the index of the member after it, so a lookup walks an
/// object's keys alone and never reads the values it passes over. It is zero
/// on every other node.
#[derive(Clone, Copy, Debug)]
struct Node {
    kind: Kind,
    a: u32,
    b: u32,
    next: u32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Tape {
    text: String,
    nodes: Vec<Node>,
    slots: Vec<u32>,
    /// How much of `text` is the source document, unchanged.
    source: usize,
    /// The members of every object of at least [`INDEXED_OBJECT_LEN`] keys,
    /// sorted by key, by the node of the object's first member. Built on the
    /// first lookup in such an object: a scan per lookup is quadratic when a
    /// reader looks up a few names once per element and a hostile document
    /// pads the object it looks them up in.
    index: OnceLock<HashMap<u32, Box<[u32]>>>,
    /// The integer every number lexeme longer than [`DIRECT_INTEGER_LEN`]
    /// spells, by node. Built on the first such read: deciding one costs its
    /// length, and a hostile document pads a lexeme many accessors read.
    integers: OnceLock<HashMap<u32, Option<u64>>>,
}

/// The longest number lexeme read as an integer on every call; a longer one
/// is decided once per tape. Indices and offsets are far shorter.
const DIRECT_INTEGER_LEN: u32 = 64;

/// The fewest members an object needs before its lookups are indexed; a scan
/// of fewer is as quick as a search.
const INDEXED_OBJECT_LEN: u32 = 32;

/// The tape an empty array borrows, so that a missing array and an empty one
/// read the same.
static EMPTY: Tape = Tape {
    text: String::new(),
    nodes: Vec::new(),
    slots: Vec::new(),
    source: 0,
    index: OnceLock::new(),
    integers: OnceLock::new(),
};

/// How a string laid out from a tree is stored: one with nothing to escape is
/// written by copying it.
fn string_kind(text: &str) -> Kind {
    if text
        .bytes()
        .any(|byte| byte == b'"' || byte == b'\\' || byte < 0x20)
    {
        Kind::Text
    } else {
        Kind::Raw
    }
}

fn offset(value: usize) -> u32 {
    u32::try_from(value).expect("a JSON tape addresses at most 4 GiB")
}

impl Tape {
    /// The key-sorted members of every large object; see [`Tape::index`].
    fn member_index(&self) -> &HashMap<u32, Box<[u32]>> {
        self.index.get_or_init(|| {
            let text = self.text.as_bytes();
            let name = |index: u32| {
                let node = self.nodes[index as usize];
                &text[node.a as usize..node.b as usize]
            };
            let mut index = HashMap::new();
            for (object, node) in self.nodes.iter().enumerate() {
                if node.kind != Kind::Object || node.a < INDEXED_OBJECT_LEN {
                    continue;
                }
                let first = object as u32 + 1;
                let mut members = Vec::with_capacity(node.a as usize);
                let mut member = first;
                for _ in 0..node.a {
                    members.push(member);
                    member = self.nodes[member as usize].next;
                }
                members.sort_by(|&left, &right| name(left).cmp(name(right)));
                index.insert(first, members.into_boxed_slice());
            }
            index
        })
    }

    /// What every long number lexeme spells; see [`Tape::integers`].
    fn long_integers(&self) -> &HashMap<u32, Option<u64>> {
        self.integers.get_or_init(|| {
            let text = self.text.as_bytes();
            (0..)
                .zip(&self.nodes)
                .filter(|(_, node)| {
                    node.kind == Kind::Number && node.b - node.a > DIRECT_INTEGER_LEN
                })
                .map(|(index, node)| {
                    (
                        index,
                        integer_lexeme(&text[node.a as usize..node.b as usize]),
                    )
                })
                .collect()
        })
    }

    /// Parses one complete JSON value.
    ///
    /// Like [`Value::parse`] this keeps open containers on the heap rather than
    /// in call frames, so the only bound on nesting is the memory the input
    /// pays for.
    pub(crate) fn parse(input: &[u8]) -> Result<Self, String> {
        if u32::try_from(input.len()).is_err() {
            return Err("JSON document exceeds 4 GiB".into());
        }
        // Everything outside a string is ASCII in valid JSON, so a document
        // that parses is valid UTF-8 as a whole; checking that once up front
        // leaves the string scanner nothing to look at but quotes, backslashes
        // and control characters.
        let source = std::str::from_utf8(input).map_err(|_| "invalid utf8")?;
        let mut parser = Parser {
            input,
            source,
            pos: 0,
            tape: Tape {
                text: String::from(source),
                // About one value per six bytes in glTF JSON.
                nodes: Vec::with_capacity(input.len() / 6 + 1),
                slots: Vec::new(),
                source: input.len(),
                index: OnceLock::new(),
                integers: OnceLock::new(),
            },
        };
        parser.document()?;
        parser.space();
        if parser.pos != input.len() {
            return Err("trailing JSON data".into());
        }
        Ok(parser.tape)
    }

    /// Lays a tree out as a tape. Its strings are kept decoded, so they are
    /// escaped again when written.
    pub(crate) fn from_value(root: &Value) -> Self {
        enum Frame<'a> {
            Array(slice::Iter<'a, Value>, usize, usize),
            Object(slice::Iter<'a, (String, Value)>, usize, Option<usize>),
        }
        let mut tape = Self::default();
        let mut stack: Vec<Frame<'_>> = Vec::new();
        let mut pending = Some(root);
        loop {
            if let Some(value) = pending.take() {
                let index = tape.nodes.len();
                match value {
                    Value::Null => tape.push(Kind::Null, 0, 0),
                    Value::Bool(false) => tape.push(Kind::False, 0, 0),
                    Value::Bool(true) => tape.push(Kind::True, 0, 0),
                    Value::Number(lexeme) => tape.push_text(Kind::Number, lexeme),
                    Value::String(text) => tape.push_text(string_kind(text), text),
                    Value::Array(items) => {
                        let slot = tape.slots.len();
                        tape.slots.push(offset(items.len()));
                        tape.slots.resize(slot + 1 + items.len(), 0);
                        tape.push(Kind::Array, slot, 0);
                        stack.push(Frame::Array(items.iter(), index, slot + 1));
                    }
                    Value::Object(members) => {
                        tape.push(Kind::Object, members.len(), 0);
                        stack.push(Frame::Object(members.iter(), index, None));
                    }
                }
            }
            let item = tape.nodes.len();
            let closed = match stack.last_mut() {
                None => return tape,
                Some(Frame::Array(rest, index, slot)) => match rest.next() {
                    Some(value) => {
                        tape.slots[*slot] = offset(item);
                        *slot += 1;
                        pending = Some(value);
                        continue;
                    }
                    None => *index,
                },
                Some(Frame::Object(rest, index, key)) => {
                    // The previous member's value is complete.
                    if let Some(key) = key.take() {
                        tape.nodes[key].next = offset(item);
                    }
                    match rest.next() {
                        Some((name, value)) => {
                            *key = Some(item);
                            tape.push_text(string_kind(name), name);
                            pending = Some(value);
                            continue;
                        }
                        None => *index,
                    }
                }
            };
            tape.nodes[closed].b = offset(item);
            stack.pop();
        }
    }

    /// The source bytes the tape was parsed from, or nothing for one laid
    /// out from a tree.
    pub(crate) fn source(&self) -> &[u8] {
        &self.text.as_bytes()[..self.source]
    }

    pub(crate) fn root(&self) -> JsonRef<'_> {
        JsonRef {
            tape: self,
            index: 0,
        }
    }

    #[inline(always)]
    fn push(&mut self, kind: Kind, a: usize, b: usize) {
        self.nodes.push(Node {
            kind,
            a: offset(a),
            b: offset(b),
            next: 0,
        });
    }

    fn push_text(&mut self, kind: Kind, text: &str) {
        let start = self.text.len();
        self.text.push_str(text);
        self.push(kind, start, self.text.len());
    }

    fn span(&self, node: Node) -> &str {
        &self.text[node.a as usize..node.b as usize]
    }
}

/// One JSON Pointer token with `~1` and `~0` undone, borrowed when it has
/// neither; `None` for a `~` followed by anything else.
fn unescape_pointer_token(token: &str) -> Option<std::borrow::Cow<'_, str>> {
    if !token.contains('~') {
        return Some(std::borrow::Cow::Borrowed(token));
    }
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars();
    while let Some(c) = chars.next() {
        if c == '~' {
            match chars.next() {
                Some('0') => out.push('~'),
                Some('1') => out.push('/'),
                _ => return None,
            }
        } else {
            out.push(c);
        }
    }
    Some(std::borrow::Cow::Owned(out))
}

/// What [`JsonRef::at`] takes: a key, which looks up an object member, or a
/// position, which looks up an array item.
///
/// Implemented for `&str`, `&String` and `usize`, the types indexing a
/// [`Value`] takes, and sealed.
pub trait JsonIndex: sealed::Sealed {
    #[doc(hidden)]
    fn index_into(self, value: JsonRef<'_>) -> Option<JsonRef<'_>>;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for &str {}
    impl Sealed for &String {}
    impl Sealed for usize {}
}

impl JsonIndex for &str {
    fn index_into(self, value: JsonRef<'_>) -> Option<JsonRef<'_>> {
        value.get(self)
    }
}

impl JsonIndex for &String {
    fn index_into(self, value: JsonRef<'_>) -> Option<JsonRef<'_>> {
        value.get(self)
    }
}

impl JsonIndex for usize {
    fn index_into(self, value: JsonRef<'_>) -> Option<JsonRef<'_>> {
        value.as_array()?.get(self)
    }
}

/// A borrowed JSON value inside a parsed document.
///
/// It is a position in the document's flat node table, so it is `Copy`, and
/// every accessor reads the table directly: nothing is decoded or allocated to
/// look at a value.
#[derive(Clone, Copy)]
pub struct JsonRef<'a> {
    tape: &'a Tape,
    index: u32,
}

/// What a position past the end of a tape reads as, which is how the null a
/// lookup falls back to is represented.
const NULL: Node = Node {
    kind: Kind::Null,
    a: 0,
    b: 0,
    next: 0,
};

impl Default for JsonRef<'_> {
    /// A JSON null that belongs to no document.
    fn default() -> Self {
        Self {
            tape: &EMPTY,
            index: 0,
        }
    }
}

impl<'a> JsonRef<'a> {
    fn node(self) -> Node {
        self.tape
            .nodes
            .get(self.index as usize)
            .copied()
            .unwrap_or(NULL)
    }
    /// Index one past this value's subtree.
    fn end(self) -> u32 {
        let node = self.node();
        match node.kind {
            Kind::Array | Kind::Object => node.b,
            _ => self.index + 1,
        }
    }
    /// Returns whether this value is JSON null.
    pub fn is_null(self) -> bool {
        self.node().kind == Kind::Null
    }
    /// Returns whether this value is an object.
    pub fn is_object(self) -> bool {
        self.node().kind == Kind::Object
    }
    /// Returns whether this value is an array.
    pub fn is_array(self) -> bool {
        self.node().kind == Kind::Array
    }
    /// Returns the boolean when this value is one.
    pub fn as_bool(self) -> Option<bool> {
        match self.node().kind {
            Kind::True => Some(true),
            Kind::False => Some(false),
            _ => None,
        }
    }
    /// Borrows the string when this value is a string.
    pub fn as_str(self) -> Option<&'a str> {
        let node = self.node();
        matches!(node.kind, Kind::Raw | Kind::Text).then(|| self.tape.span(node))
    }
    /// Borrows a number's lexeme exactly as the document spells it.
    pub fn as_number(self) -> Option<&'a str> {
        let node = self.node();
        (node.kind == Kind::Number).then(|| self.tape.span(node))
    }
    /// Parses a non-negative integer without changing its stored lexeme:
    /// an integer, or one written with a zero fraction or an exponent.
    pub fn as_u64(self) -> Option<u64> {
        let node = self.node();
        if node.kind != Kind::Number {
            return None;
        }
        if node.b - node.a > DIRECT_INTEGER_LEN {
            return *self.tape.long_integers().get(&self.index)?;
        }
        integer_lexeme(
            self.tape
                .text
                .as_bytes()
                .get(node.a as usize..node.b as usize)?,
        )
    }
    /// Parses a JSON number as `f64` without changing its stored lexeme.
    pub fn as_f64(self) -> Option<f64> {
        self.as_number()?.parse().ok()
    }
    /// Returns the members when this value is an object.
    pub fn as_object(self) -> Option<JsonObject<'a>> {
        let node = self.node();
        (node.kind == Kind::Object).then_some(JsonObject {
            tape: self.tape,
            first: self.index + 1,
            len: node.a,
        })
    }
    /// Returns the items when this value is an array.
    pub fn as_array(self) -> Option<JsonArray<'a>> {
        let node = self.node();
        (node.kind == Kind::Array).then(|| {
            let start = node.a as usize + 1;
            let len = self.tape.slots[start - 1] as usize;
            JsonArray {
                tape: self.tape,
                items: &self.tape.slots[start..start + len],
            }
        })
    }
    /// Looks up an object member by key.
    pub fn get(self, key: &str) -> Option<JsonRef<'a>> {
        self.as_object()?.get(key)
    }
    /// Looks up a member by key or an item by position, and reads as null when
    /// there is none.
    ///
    /// This is what indexing a [`Value`] does, so `value["meshes"][0]["name"]`
    /// on the tree is `value.at("meshes").at(0).at("name")` here: a step that
    /// finds nothing, or that is taken into a value that is neither an object
    /// nor an array, carries on as null rather than ending the chain. [`get`]
    /// is the form that says whether a member was there.
    ///
    /// [`get`]: Self::get
    pub fn at(self, index: impl JsonIndex) -> JsonRef<'a> {
        index.index_into(self).unwrap_or_default()
    }
    /// Resolves a JSON Pointer (RFC 6901) against this value.
    ///
    /// The empty pointer is this value; otherwise each `/`-separated token
    /// names an object member, with `~1` standing for `/` and `~0` for `~`, or
    /// an array item by its decimal position. `KHR_animation_pointer` names the
    /// property an animation drives this way, `/nodes/0/translation` for one.
    ///
    /// `None` when a token finds nothing, when the pointer does not start with
    /// `/`, for a `~` not followed by `0` or `1`, and for a position with a
    /// leading zero or the `-` that means one past an array's end.
    pub fn pointer(self, pointer: &str) -> Option<JsonRef<'a>> {
        if pointer.is_empty() {
            return Some(self);
        }
        let mut value = self;
        for token in pointer.strip_prefix('/')?.split('/') {
            let token = unescape_pointer_token(token)?;
            value = if value.is_array() {
                value.pointer_item(&token)?
            } else {
                value.get(&token)?
            };
        }
        Some(value)
    }

    /// The array item a JSON pointer token names: a decimal position without
    /// a leading zero.
    fn pointer_item(self, token: &str) -> Option<JsonRef<'a>> {
        let digits = token.as_bytes();
        let canonical = !digits.is_empty()
            && digits.iter().all(u8::is_ascii_digit)
            && (digits.len() == 1 || digits[0] != b'0');
        if !canonical {
            return None;
        }
        self.as_array()?.get(token.parse().ok()?)
    }
    /// Copies this value out as an owned tree.
    pub fn to_value(self) -> Value {
        // A container being rebuilt: what is left to copy and what has been
        // copied so far. Object frames also carry the key whose value is
        // being copied.
        enum Frame<'a> {
            Array(JsonItems<'a>, Vec<Value>),
            Object(JsonMembers<'a>, Vec<(String, Value)>, &'a str),
        }
        let mut stack: Vec<Frame<'_>> = Vec::new();
        let mut source = Some(self);
        let mut done: Option<Value> = None;
        loop {
            if let Some(value) = source.take() {
                let node = value.node();
                match node.kind {
                    Kind::Null => done = Some(Value::Null),
                    Kind::False => done = Some(Value::Bool(false)),
                    Kind::True => done = Some(Value::Bool(true)),
                    Kind::Number => done = Some(Value::Number(value.tape.span(node).into())),
                    Kind::Raw | Kind::Text => {
                        done = Some(Value::String(value.tape.span(node).into()));
                    }
                    Kind::Array => {
                        let items = value.as_array().unwrap_or_default();
                        stack.push(Frame::Array(items.iter(), Vec::with_capacity(items.len())));
                    }
                    Kind::Object => {
                        let members = value.as_object().unwrap_or_default();
                        stack.push(Frame::Object(
                            members.iter(),
                            Vec::with_capacity(members.len()),
                            "",
                        ));
                    }
                }
            }
            let finished = match stack.last_mut() {
                None => return done.expect("the root value is copied before the stack empties"),
                Some(Frame::Array(rest, out)) => {
                    if let Some(value) = done.take() {
                        out.push(value);
                    }
                    source = rest.next();
                    source.is_none()
                }
                Some(Frame::Object(rest, out, key)) => {
                    if let Some(value) = done.take() {
                        out.push(((*key).to_owned(), value));
                    }
                    match rest.next() {
                        Some((next_key, next)) => {
                            *key = next_key;
                            source = Some(next);
                            false
                        }
                        None => true,
                    }
                }
            };
            if finished {
                done = Some(
                    match stack.pop().expect("a frame was just observed on the stack") {
                        Frame::Array(_, out) => Value::Array(out),
                        Frame::Object(_, out, _) => Value::Object(out),
                    },
                );
            }
        }
    }
    /// Serializes this value as whitespace-free JSON.
    pub fn to_vec(self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(&mut out);
        out
    }
    /// Writes the subtree in one pass over its nodes, which are already in
    /// document order; the only state is the stack of open containers.
    pub(crate) fn write(self, out: &mut Vec<u8>) {
        self.write_patched(out, &Patches::default());
    }
    /// Writes the subtree with `patches` applied on the way, which edits the
    /// output without building a tree to edit.
    pub(crate) fn write_patched(self, out: &mut Vec<u8>, patches: &Patches) {
        // An open container: its node, the index its subtree ends at, whether
        // it is an object, whether its next node is a key, and whether a
        // separator is owed before its next entry.
        struct Open {
            node: u32,
            end: u32,
            object: bool,
            key_next: bool,
            separate: bool,
        }
        let close = |container: Open, out: &mut Vec<u8>| {
            if !container.object {
                out.push(b']');
                return;
            }
            if let Ok(at) = patches
                .append
                .binary_search_by_key(&container.node, |(node, _)| *node)
            {
                if container.separate {
                    out.push(b',');
                }
                out.extend_from_slice(&patches.append[at].1);
            }
            out.push(b'}');
        };
        let mut replace = patches.replace.iter().peekable();
        let mut open: Vec<Open> = Vec::new();
        let mut index = self.index;
        while index < self.end() {
            while open.last().is_some_and(|container| container.end == index) {
                close(open.pop().expect("a container was just observed"), out);
            }
            let mut key = false;
            if let Some(container) = open.last_mut() {
                if (!container.object || container.key_next)
                    && mem::replace(&mut container.separate, true)
                {
                    out.push(b',');
                }
                if container.object {
                    key = container.key_next;
                    container.key_next = !key;
                }
            }
            // A patch inside a subtree that an earlier one replaced is never
            // reached; it is passed over here.
            while replace.next_if(|(node, _)| *node < index).is_some() {}
            let here = JsonRef {
                tape: self.tape,
                index,
            };
            if let Some((_, text)) = replace.next_if(|(node, _)| *node == index) {
                out.extend_from_slice(text);
                index = here.end();
                continue;
            }
            // Through `node` rather than indexing `nodes`: a position past the
            // tape, which is what a missing `at` and `JsonRef::default` are,
            // reads and writes as null.
            let node = here.node();
            match node.kind {
                Kind::Null => out.extend_from_slice(b"null"),
                Kind::False => out.extend_from_slice(b"false"),
                Kind::True => out.extend_from_slice(b"true"),
                Kind::Number => out.extend_from_slice(self.tape.span(node).as_bytes()),
                Kind::Raw => {
                    out.push(b'"');
                    out.extend_from_slice(self.tape.span(node).as_bytes());
                    out.push(b'"');
                }
                Kind::Text => write_string(out, self.tape.span(node)),
                Kind::Array | Kind::Object => {
                    let object = node.kind == Kind::Object;
                    out.push(if object { b'{' } else { b'[' });
                    open.push(Open {
                        node: index,
                        end: node.b,
                        object,
                        key_next: true,
                        separate: false,
                    });
                }
            }
            if key {
                out.push(b':');
            }
            index += 1;
        }
        while let Some(container) = open.pop() {
            close(container, out);
        }
    }
}

/// Edits for [`JsonRef::write_patched`]. `replace` writes the given JSON in
/// place of the value at a node, subtree and all. `append` adds members,
/// spelled `"key":value` and joined by commas, at the end of the object at a
/// node. Each list is kept sorted by node index and names a node at most
/// once, and only values are replaced, never keys.
#[derive(Default)]
pub(crate) struct Patches {
    replace: Vec<(u32, Vec<u8>)>,
    append: Vec<(u32, Vec<u8>)>,
}

impl Patches {
    /// Writes `json` in place of `value`.
    pub(crate) fn replace(&mut self, value: JsonRef<'_>, json: Vec<u8>) {
        Self::insert(&mut self.replace, value.index, json);
    }
    /// Adds `members` at the end of `object`.
    pub(crate) fn append(&mut self, object: JsonRef<'_>, members: Vec<u8>) {
        Self::insert(&mut self.append, object.index, members);
    }
    /// Inserts in order. Patches arrive close to document order and are few,
    /// so this costs less, in time and in code, than sorting them afterwards.
    fn insert(list: &mut Vec<(u32, Vec<u8>)>, node: u32, text: Vec<u8>) {
        let at = list.partition_point(|(other, _)| *other < node);
        list.insert(at, (node, text));
    }
}

impl PartialEq for JsonRef<'_> {
    /// Compares the two subtrees node by node. Document order and the entry
    /// count of every container fix a tree's shape, so equal node sequences
    /// are equal trees, and the comparison needs no stack.
    fn eq(&self, other: &Self) -> bool {
        let (left, right) = (self.index..self.end(), other.index..other.end());
        if left.len() != right.len() {
            return false;
        }
        left.zip(right).all(|(a, b)| {
            let (a, b) = (
                JsonRef {
                    tape: self.tape,
                    index: a,
                },
                JsonRef {
                    tape: other.tape,
                    index: b,
                },
            );
            let (x, y) = (a.node(), b.node());
            match (x.kind, y.kind) {
                (Kind::Raw | Kind::Text, Kind::Raw | Kind::Text) | (Kind::Number, Kind::Number) => {
                    a.tape.span(x) == b.tape.span(y)
                }
                (Kind::Array, Kind::Array) => {
                    a.as_array().map(|v| v.len()) == b.as_array().map(|v| v.len())
                }
                (Kind::Object, Kind::Object) => x.a == y.a,
                (x, y) => x == y,
            }
        })
    }
}

impl fmt::Debug for JsonRef<'_> {
    /// Renders the value as JSON text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.to_vec()))
    }
}

impl fmt::Debug for JsonObject<'_> {
    /// The members as a map, each value as JSON text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl fmt::Debug for JsonArray<'_> {
    /// The items as a list, each as JSON text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The members of a JSON object, in document order.
#[derive(Clone, Copy)]
pub struct JsonObject<'a> {
    tape: &'a Tape,
    first: u32,
    len: u32,
}

impl Default for JsonObject<'_> {
    fn default() -> Self {
        Self {
            tape: &EMPTY,
            first: 0,
            len: 0,
        }
    }
}

/// Resolves many JSON pointers against one document as
/// [`JsonRef::pointer`] does, indexing the members of each large object it
/// passes through the first time, so that `n` pointers into an object of `n`
/// members cost `O(n)` rather than the `O(n²)` of a member scan per pointer.
pub(crate) struct PointerResolver<'a> {
    root: JsonRef<'a>,
    /// Members by key, first occurrence kept as [`JsonObject::get`] finds it,
    /// for each object indexed so far, keyed by its position on the tape.
    objects: std::collections::HashMap<u32, std::collections::HashMap<&'a str, JsonRef<'a>>>,
}

impl<'a> PointerResolver<'a> {
    /// Below this many members a scan is as cheap as building an index.
    const INDEXED_MEMBERS: usize = 16;

    pub(crate) fn new(root: JsonRef<'a>) -> Self {
        Self {
            root,
            objects: std::collections::HashMap::new(),
        }
    }

    /// What `pointer` names, as [`JsonRef::pointer`] on the root says.
    pub(crate) fn resolve(&mut self, pointer: &str) -> Option<JsonRef<'a>> {
        if pointer.is_empty() {
            return Some(self.root);
        }
        let mut value = self.root;
        for token in pointer.strip_prefix('/')?.split('/') {
            let token = unescape_pointer_token(token)?;
            value = if value.is_array() {
                value.pointer_item(&token)?
            } else {
                let object = value.as_object()?;
                if object.len() < Self::INDEXED_MEMBERS {
                    object.get(&token)?
                } else {
                    let members = self.objects.entry(value.index).or_insert_with(|| {
                        let mut members = std::collections::HashMap::with_capacity(object.len());
                        for (key, member) in object.iter() {
                            members.entry(key).or_insert(member);
                        }
                        members
                    });
                    *members.get(token.as_ref())?
                }
            };
        }
        Some(value)
    }
}

impl<'a> JsonObject<'a> {
    /// Returns the number of members, duplicates included.
    pub fn len(self) -> usize {
        self.len as usize
    }
    /// Returns whether the object has no members.
    pub fn is_empty(self) -> bool {
        self.len == 0
    }
    /// Looks up the first member with this key.
    ///
    /// Every field a reader asks for is found here, so the scan compares key
    /// bytes in place rather than going through [`JsonRef::as_str`], whose
    /// `str` slicing checks character boundaries on every key it passes.
    pub fn get(self, key: &str) -> Option<JsonRef<'a>> {
        let nodes = &self.tape.nodes;
        let text = self.tape.text.as_bytes();
        let key = key.as_bytes();
        if self.len >= INDEXED_OBJECT_LEN {
            if let Some(sorted) = self.tape.member_index().get(&self.first) {
                let name = |index: u32| {
                    let node = nodes[index as usize];
                    &text[node.a as usize..node.b as usize]
                };
                // Sorted stably, so the first of equal keys is the member
                // that comes first in the object.
                let at = sorted.partition_point(|&index| name(index) < key);
                return sorted
                    .get(at)
                    .filter(|&&index| name(index) == key)
                    .map(|&index| JsonRef {
                        tape: self.tape,
                        index: index + 1,
                    });
            }
        }
        let mut index = self.first as usize;
        for _ in 0..self.len {
            let Some(name) = nodes.get(index) else {
                break;
            };
            // Most keys differ from the one asked for in length, which is
            // decided before any text is looked at.
            let (start, end) = (name.a as usize, name.b as usize);
            if end.wrapping_sub(start) == key.len() && text.get(start..end) == Some(key) {
                return Some(JsonRef {
                    tape: self.tape,
                    index: index as u32 + 1,
                });
            }
            index = name.next as usize;
        }
        None
    }
    /// Iterates over the members as key and value pairs.
    pub fn iter(self) -> JsonMembers<'a> {
        JsonMembers {
            tape: self.tape,
            index: self.first,
            left: self.len,
            collected: None,
        }
    }
}

impl<'a> IntoIterator for JsonObject<'a> {
    type Item = (&'a str, JsonRef<'a>);
    type IntoIter = JsonMembers<'a>;
    fn into_iter(self) -> JsonMembers<'a> {
        self.iter()
    }
}

/// Iterator over the members of a [`JsonObject`].
///
/// Members are linked forward only, so the first step taken from the back
/// walks what is left once and keeps the members' positions; iterating from
/// the front alone allocates nothing.
#[derive(Clone)]
pub struct JsonMembers<'a> {
    tape: &'a Tape,
    /// The next member from the front, while nothing has been collected.
    index: u32,
    left: u32,
    /// The remaining members' key positions, once a step from the back has
    /// collected them, with the front and back cursors into them.
    collected: Option<(Vec<u32>, usize, usize)>,
}

impl<'a> JsonMembers<'a> {
    fn member(&self, key: u32) -> (&'a str, JsonRef<'a>) {
        let tape = self.tape;
        let value = JsonRef {
            tape,
            index: key + 1,
        };
        let key = JsonRef { tape, index: key };
        (key.as_str().unwrap_or_default(), value)
    }
}

impl<'a> Iterator for JsonMembers<'a> {
    type Item = (&'a str, JsonRef<'a>);
    fn next(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let key = match &mut self.collected {
            Some((keys, front, _)) => {
                *front += 1;
                keys[*front - 1]
            }
            None => {
                let key = self.index;
                self.index = JsonRef {
                    tape: self.tape,
                    index: key,
                }
                .node()
                .next;
                key
            }
        };
        Some(self.member(key))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left as usize, Some(self.left as usize))
    }
}

impl DoubleEndedIterator for JsonMembers<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        if self.collected.is_none() {
            let mut keys = Vec::with_capacity(self.left as usize);
            let mut index = self.index;
            for _ in 0..self.left {
                keys.push(index);
                index = JsonRef {
                    tape: self.tape,
                    index,
                }
                .node()
                .next;
            }
            let back = keys.len();
            self.collected = Some((keys, 0, back));
        }
        self.left -= 1;
        let (keys, _, back) = self.collected.as_mut()?;
        *back -= 1;
        let key = keys[*back];
        Some(self.member(key))
    }
}

impl ExactSizeIterator for JsonMembers<'_> {}

/// The items of a JSON array, each reachable by position in one step.
#[derive(Clone, Copy)]
pub struct JsonArray<'a> {
    tape: &'a Tape,
    items: &'a [u32],
}

impl Default for JsonArray<'_> {
    fn default() -> Self {
        Self {
            tape: &EMPTY,
            items: &[],
        }
    }
}

impl<'a> JsonArray<'a> {
    /// Returns the number of items.
    pub fn len(self) -> usize {
        self.items.len()
    }
    /// Returns whether the array has no items.
    pub fn is_empty(self) -> bool {
        self.items.is_empty()
    }
    /// Returns the item at `index`.
    pub fn get(self, index: usize) -> Option<JsonRef<'a>> {
        self.items.get(index).map(|&index| JsonRef {
            tape: self.tape,
            index,
        })
    }
    /// Iterates over the items in order.
    pub fn iter(self) -> JsonItems<'a> {
        JsonItems {
            tape: self.tape,
            items: self.items.iter(),
        }
    }
}

impl<'a> IntoIterator for JsonArray<'a> {
    type Item = JsonRef<'a>;
    type IntoIter = JsonItems<'a>;
    fn into_iter(self) -> JsonItems<'a> {
        self.iter()
    }
}

/// Iterator over the items of a [`JsonArray`].
#[derive(Clone)]
pub struct JsonItems<'a> {
    tape: &'a Tape,
    items: slice::Iter<'a, u32>,
}

impl<'a> Iterator for JsonItems<'a> {
    type Item = JsonRef<'a>;
    fn next(&mut self) -> Option<JsonRef<'a>> {
        self.items.next().map(|&index| JsonRef {
            tape: self.tape,
            index,
        })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.items.size_hint()
    }
}

impl DoubleEndedIterator for JsonItems<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.items.next_back().map(|&index| JsonRef {
            tape: self.tape,
            index,
        })
    }
}

impl ExactSizeIterator for JsonItems<'_> {}

/// A container the parser has opened but not yet closed.
struct Frame {
    node: usize,
    /// Arrays: where this array's item indexes start on the shared pending
    /// stack. Objects: the members closed so far.
    entries: usize,
    object: bool,
    /// Objects: the node of the key whose value is being parsed.
    key: usize,
}

struct Parser<'a> {
    input: &'a [u8],
    /// The input as text, which the string decoder copies runs out of.
    source: &'a str,
    pos: usize,
    tape: Tape,
}

// The WASM modules build this crate at `opt-level = "z"`, which leaves the
// small steps below as calls, once per byte or value. Forced inline, together
// with `Tape::push`, they parse a large document about a quarter faster there,
// for a few hundred bytes of module.
impl Parser<'_> {
    #[inline(always)]
    fn space(&mut self) {
        while self
            .input
            .get(self.pos)
            .is_some_and(|c| c.is_ascii_whitespace())
        {
            self.pos += 1;
        }
    }
    #[inline(always)]
    fn take(&mut self, c: u8) -> bool {
        self.space();
        if self.input.get(self.pos) == Some(&c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    /// Parses one value, holding open containers on the heap.
    ///
    /// The items of every open array wait on one shared stack as node
    /// indexes, and an array that closes moves its own off the top into the
    /// slot table, so each array's items end up contiguous there however the
    /// arrays nest.
    fn document(&mut self) -> Result<(), String> {
        let mut stack: Vec<Frame> = Vec::new();
        let mut pending: Vec<u32> = Vec::new();
        'value: loop {
            self.space();
            if stack.last().is_some_and(|frame| !frame.object) {
                pending.push(offset(self.tape.nodes.len()));
            }
            match self.input.get(self.pos).copied() {
                Some(open @ (b'{' | b'[')) => {
                    self.pos += 1;
                    let node = self.tape.nodes.len();
                    let object = open == b'{';
                    if object {
                        self.tape.push(Kind::Object, 0, 0);
                    } else {
                        let slot = self.tape.slots.len();
                        self.tape.push(Kind::Array, slot, 0);
                    }
                    if self.take(if object { b'}' } else { b']' }) {
                        if !object {
                            self.tape.slots.push(0);
                        }
                        self.tape.nodes[node].b = offset(node + 1);
                    } else {
                        stack.push(Frame {
                            node,
                            entries: if object { 0 } else { pending.len() },
                            object,
                            key: node + 1,
                        });
                        if object {
                            self.key()?;
                        }
                        continue 'value;
                    }
                }
                Some(b'"') => self.string()?,
                Some(b't') => self.literal(b"true", Kind::True)?,
                Some(b'f') => self.literal(b"false", Kind::False)?,
                Some(b'n') => self.literal(b"null", Kind::Null)?,
                Some(b'-' | b'0'..=b'9') => self.number()?,
                _ => return Err("expected JSON value".into()),
            }
            // Close every container that ends here.
            loop {
                let Some(frame) = stack.last_mut() else {
                    return Ok(());
                };
                if frame.object {
                    frame.entries += 1;
                    self.tape.nodes[frame.key].next = offset(self.tape.nodes.len());
                }
                let object = frame.object;
                if self.take(if object { b'}' } else { b']' }) {
                    let frame = stack.pop().expect("a frame was just observed on the stack");
                    let end = offset(self.tape.nodes.len());
                    if object {
                        self.tape.nodes[frame.node].a = offset(frame.entries);
                    } else {
                        let slot = self.tape.slots.len();
                        self.tape.slots.push(offset(pending.len() - frame.entries));
                        self.tape.slots.extend(pending.drain(frame.entries..));
                        self.tape.nodes[frame.node].a = offset(slot);
                    }
                    self.tape.nodes[frame.node].b = end;
                    continue;
                }
                if !self.take(b',') {
                    return Err(if object {
                        "missing object comma"
                    } else {
                        "missing array comma"
                    }
                    .into());
                }
                if object {
                    if let Some(frame) = stack.last_mut() {
                        frame.key = self.tape.nodes.len();
                    }
                    self.key()?;
                }
                continue 'value;
            }
        }
    }
    /// Consumes one object key and the colon that must follow it.
    fn key(&mut self) -> Result<(), String> {
        self.space();
        if self.input.get(self.pos) != Some(&b'"') {
            return Err("object key is not a string".into());
        }
        self.string()?;
        if !self.take(b':') {
            return Err("missing object colon".into());
        }
        Ok(())
    }
    fn literal(&mut self, s: &[u8], kind: Kind) -> Result<(), String> {
        if self.input.get(self.pos..self.pos + s.len()) == Some(s) {
            self.pos += s.len();
            self.tape.push(kind, 0, 0);
            Ok(())
        } else {
            Err("invalid JSON literal".into())
        }
    }
    /// Scans a string. The input is valid UTF-8 as a whole, so only quotes,
    /// backslashes and control characters need a look; a string without a
    /// backslash is its own lexeme and is not copied.
    fn string(&mut self) -> Result<(), String> {
        self.pos += 1;
        let start = self.pos;
        loop {
            match *self.input.get(self.pos).ok_or("unterminated string")? {
                b'"' => {
                    self.tape.push(Kind::Raw, start, self.pos);
                    self.pos += 1;
                    return Ok(());
                }
                b'\\' => return self.escaped(start),
                0..=0x1f => return Err("control character in string".into()),
                _ => self.pos += 1,
            }
        }
    }
    /// Decodes a string that has an escape in it onto the end of the text
    /// buffer.
    fn escaped(&mut self, start: usize) -> Result<(), String> {
        let from = self.tape.text.len();
        // Every run copied ends just before an ASCII quote or backslash, so
        // it is a whole number of UTF-8 sequences of the source.
        let mut run = start;
        loop {
            let b = *self.input.get(self.pos).ok_or("unterminated string")?;
            match b {
                b'"' | b'\\' => {
                    self.tape.text.push_str(&self.source[run..self.pos]);
                    self.pos += 1;
                    if b == b'"' {
                        let to = self.tape.text.len();
                        // The source is checked against 4 GiB, but decoded
                        // escapes are appended to it, so the text can pass
                        // what a node's offsets address.
                        if u32::try_from(to).is_err() {
                            return Err(
                                "JSON document exceeds 4 GiB once its escapes are decoded".into()
                            );
                        }
                        self.tape.push(Kind::Text, from, to);
                        return Ok(());
                    }
                    let escape = *self.input.get(self.pos).ok_or("bad escape")?;
                    self.pos += 1;
                    let ch = match escape {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode()?,
                        _ => return Err("invalid escape".into()),
                    };
                    self.tape.text.push(ch);
                    run = self.pos;
                }
                0..=0x1f => return Err("control character in string".into()),
                _ => self.pos += 1,
            }
        }
    }
    /// Decodes a `\u` escape, and the low surrogate escape that must follow a
    /// high one.
    fn unicode(&mut self) -> Result<char, String> {
        let first = self.unicode_escape()?;
        let scalar = match first {
            0xd800..=0xdbff => {
                if self.input.get(self.pos..self.pos + 2) != Some(b"\\u") {
                    return Err("unpaired high surrogate".into());
                }
                self.pos += 2;
                let second = self.unicode_escape()?;
                if !(0xdc00..=0xdfff).contains(&second) {
                    return Err("invalid low surrogate".into());
                }
                0x1_0000 + (u32::from(first - 0xd800) << 10) + u32::from(second - 0xdc00)
            }
            0xdc00..=0xdfff => return Err("unpaired low surrogate".into()),
            value => u32::from(value),
        };
        char::from_u32(scalar).ok_or_else(|| "invalid unicode scalar".into())
    }
    fn unicode_escape(&mut self) -> Result<u16, String> {
        let hex = self
            .input
            .get(self.pos..self.pos + 4)
            .ok_or("short unicode escape")?;
        self.pos += 4;
        // Four hex digits exactly: `from_str_radix` would also take a sign.
        if !hex.iter().all(u8::is_ascii_hexdigit) {
            return Err("invalid unicode escape".into());
        }
        let text = std::str::from_utf8(hex).map_err(|_| "invalid unicode escape")?;
        u16::from_str_radix(text, 16).map_err(|_| "invalid unicode escape".into())
    }
    #[inline(always)]
    fn digits(&mut self) {
        while self.input.get(self.pos).is_some_and(u8::is_ascii_digit) {
            self.pos += 1;
        }
    }
    fn number(&mut self) -> Result<(), String> {
        let start = self.pos;
        if self.input.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        match self.input.get(self.pos) {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                self.digits();
            }
            _ => return Err("invalid number".into()),
        }
        if self.input.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            if !self.input.get(self.pos).is_some_and(u8::is_ascii_digit) {
                return Err("invalid number fraction".into());
            }
            self.digits();
        }
        if matches!(self.input.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.input.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !self.input.get(self.pos).is_some_and(u8::is_ascii_digit) {
                return Err("invalid number exponent".into());
            }
            self.digits();
        }
        self.tape.push(Kind::Number, start, self.pos);
        Ok(())
    }
}

/// The non-negative integer a JSON number lexeme spells, exactly. glTF lets
/// an integer be written "as decimals with a zero fractional part or by using
/// exponent notation", so `3`, `3.0`, `30e-1` and `0.3e1` are all 3; a value
/// with a fractional part, a negative one other than zero, or one past `u64`
/// is `None`. Indices are most of what a glTF reader parses, so plain digits
/// take a direct path.
pub(crate) fn integer_lexeme(lexeme: &[u8]) -> Option<u64> {
    let digits = |bytes: &[u8]| -> Option<u64> {
        bytes.iter().try_fold(0u64, |value, &digit| {
            if !digit.is_ascii_digit() {
                return None;
            }
            value.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
        })
    };
    if !lexeme.is_empty() && lexeme.iter().all(u8::is_ascii_digit) {
        return digits(lexeme);
    }
    let (negative, rest) = match lexeme.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, lexeme),
    };
    let (mantissa, exponent) = match rest.iter().position(|&byte| matches!(byte, b'e' | b'E')) {
        Some(at) => (&rest[..at], Some(&rest[at + 1..])),
        None => (rest, None),
    };
    let (whole, fraction) = match mantissa.iter().position(|&byte| byte == b'.') {
        Some(at) => (&mantissa[..at], &mantissa[at + 1..]),
        None => (mantissa, &[][..]),
    };
    if whole.is_empty()
        || !whole.iter().chain(fraction).all(u8::is_ascii_digit)
        || mantissa.contains(&b'.') && fraction.is_empty()
    {
        return None;
    }
    // The significant digits, without leading or trailing zeros, and the
    // power of ten they are scaled by.
    let significant: Vec<u8> = whole.iter().chain(fraction).copied().collect();
    let start = significant
        .iter()
        .position(|&digit| digit != b'0')
        .unwrap_or(significant.len());
    let end = significant
        .iter()
        .rposition(|&digit| digit != b'0')
        .map_or(start, |last| last + 1);
    if start == end {
        // Zero, however it is spelled; the exponent must still be one.
        if let Some(exponent) = exponent {
            let exponent = exponent
                .strip_prefix(b"+")
                .or_else(|| exponent.strip_prefix(b"-"))
                .unwrap_or(exponent);
            if exponent.is_empty() || !exponent.iter().all(u8::is_ascii_digit) {
                return None;
            }
        }
        return Some(0);
    }
    if negative {
        return None;
    }
    let mut scale =
        i64::try_from(significant.len() - end).ok()? - i64::try_from(fraction.len()).ok()?;
    if let Some(exponent) = exponent {
        let (sign, magnitude) = match exponent.split_first() {
            Some((b'-', rest)) => (-1, rest),
            Some((b'+', rest)) => (1, rest),
            _ => (1, exponent),
        };
        if magnitude.is_empty() || !magnitude.iter().all(u8::is_ascii_digit) {
            return None;
        }
        // The digits shift the scale by at most the lexeme's length, so an
        // exponent past that length plus 40 leaves a value of more than 20
        // digits, beyond `u64`, or a fraction, whatever the digits are:
        // saturating there keeps both answers, and below it the exponent is
        // counted exactly.
        let bound = i64::try_from(lexeme.len()).ok()? + 40;
        let magnitude = magnitude.iter().try_fold(0i64, |value, &digit| {
            Some((value * 10 + i64::from(digit - b'0')).min(bound))
        })?;
        scale += sign * magnitude;
    }
    if !(0..=20).contains(&scale) {
        return None;
    }
    let mut value = digits(&significant[start..end])?;
    for _ in 0..scale {
        value = value.checked_mul(10)?;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup in an object large enough to be indexed finds what a scan of
    /// its members finds: the first of duplicate keys, nothing for a missing
    /// one, and an escaped key by what it decodes to.
    #[test]
    fn indexed_lookup_finds_what_a_scan_finds() {
        let mut members: Vec<String> = (0..80).rev().map(|i| format!(r#""k{i}":{i}"#)).collect();
        members.insert(7, r#""k5":"first""#.into());
        members.push(r#""k5":"last""#.into());
        members.push(r#""a\u0062":1"#.into());
        let json = format!("{{{}}}", members.join(","));
        let tape = Tape::parse(json.as_bytes()).unwrap();
        let object = tape.root().as_object().unwrap();
        assert!(object.len() as u32 >= INDEXED_OBJECT_LEN);
        let scan = |key: &str| {
            object
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| value.index)
        };
        for key in (0..90)
            .map(|i| format!("k{i}"))
            .chain(["".into(), "ab".into(), "k".into()])
        {
            assert_eq!(
                object.get(&key).map(|value| value.index),
                scan(&key),
                "{key}"
            );
        }
        assert_eq!(object.get("k5").unwrap().as_str(), Some("first"));
        assert!(object.get("ab").is_some());
    }

    /// An integer may be written with a zero fraction or an exponent, and is
    /// read exactly; anything with a fractional part, below zero or past
    /// `u64` is not an integer.
    #[test]
    fn integer_lexeme_reads_every_spelling_of_an_integer() {
        for (lexeme, value) in [
            ("0", Some(0)),
            ("5126", Some(5126)),
            ("5126.0", Some(5126)),
            ("5126.000", Some(5126)),
            ("3e0", Some(3)),
            ("3E+2", Some(300)),
            ("30e-1", Some(3)),
            ("0.3e1", Some(3)),
            ("1.5e1", Some(15)),
            ("-0", Some(0)),
            ("-0.0e5", Some(0)),
            ("0e99999999999999999999", Some(0)),
            ("18446744073709551615", Some(u64::MAX)),
            ("1.8446744073709551615e19", Some(u64::MAX)),
            ("18446744073709551616", None),
            ("1e20", None),
            ("1e99999999999999999999", None),
            ("1.5", None),
            ("15e-1", None),
            ("1e-99999999999999999999", None),
            ("-1", None),
            ("-3.0", None),
        ] {
            assert_eq!(integer_lexeme(lexeme.as_bytes()), value, "{lexeme}");
            let tape = Tape::parse(format!("[{lexeme}]").as_bytes()).unwrap();
            let item = tape.root().as_array().unwrap().iter().next().unwrap();
            assert_eq!(item.as_u64(), value, "{lexeme}");
        }
        // Mantissas longer than any exponent bound a fixed cap would choose.
        let zeros = |count: usize| "0".repeat(count);
        for (lexeme, value) in [
            (format!("0.{}1e1010", zeros(999)), Some(10_000_000_000)),
            (format!("1{}e-1005", zeros(1005)), Some(1)),
            (format!("1{}e-1005", zeros(1000)), None),
            (format!("1{}e-100000", zeros(100_000)), Some(1)),
        ] {
            assert_eq!(integer_lexeme(lexeme.as_bytes()), value, "{}", lexeme.len());
            let tape = Tape::parse(format!("[{lexeme},{lexeme}]").as_bytes()).unwrap();
            for item in tape.root().as_array().unwrap().iter() {
                assert_eq!(item.as_u64(), value, "{}", lexeme.len());
            }
        }
    }

    /// A long number lexeme is decided once per tape, not once per read: a
    /// document that pads the offset many accessors read is otherwise
    /// quadratic in the padding.
    #[test]
    fn long_integer_lexemes_are_read_in_constant_time() {
        // Rescanned per read, 2000 reads cost about 2000 parses; decided once,
        // about one. The bound sits far from both, and each side is the
        // fastest of a few runs, so a loaded machine moves neither across it.
        let json = format!(r#"{{"byteOffset":0.{}}}"#, "0".repeat(200_000));
        let fastest = |run: &dyn Fn() -> std::time::Duration| (0..3).map(|_| run()).min().unwrap();
        let parsed = fastest(&|| {
            let start = std::time::Instant::now();
            std::hint::black_box(Tape::parse(json.as_bytes()).unwrap());
            start.elapsed()
        });
        let read = fastest(&|| {
            let tape = Tape::parse(json.as_bytes()).unwrap();
            let offset = tape.root().as_object().unwrap().get("byteOffset").unwrap();
            let start = std::time::Instant::now();
            for _ in 0..2_000 {
                assert_eq!(offset.as_u64(), Some(0));
            }
            start.elapsed()
        });
        assert!(read < parsed * 100, "{read:?} to read, {parsed:?} to parse");
    }

    /// The resolver finds what `JsonRef::pointer` finds, for every kind of
    /// pointer, in large objects and small ones alike, and indexes each large
    /// object once instead of scanning it per pointer.
    #[test]
    fn pointer_resolver_agrees_with_pointer_and_indexes_large_objects() {
        let keys: Vec<String> = (0..40).map(|index| format!("k{index}")).collect();
        let members: Vec<String> = keys
            .iter()
            .map(|key| format!(r#""{key}":{{"a":[1,{{"b":2}}]}}"#))
            .collect();
        let json = format!(
            r#"{{"big":{{{},"k3":"duplicate","a/b":1,"m~n":2,"":3}},"small":{{"x":[0,1,2]}}}}"#,
            members.join(",")
        );
        let tape = Tape::parse(json.as_bytes()).unwrap();
        let root = tape.root();
        let mut pointers: Vec<String> = keys
            .iter()
            .flat_map(|key| {
                [
                    format!("/big/{key}"),
                    format!("/big/{key}/a/1/b"),
                    format!("/big/{key}/a/01"),
                    format!("/big/{key}/missing"),
                ]
            })
            .collect();
        pointers.extend(
            [
                "",
                "/",
                "/big/",
                "/big/a~1b",
                "/big/m~0n",
                "/big/m~2n",
                "/big/k3",
                "/small/x/2",
                "/small/x/3",
                "/small/x/-",
                "big",
                "/nothing",
            ]
            .map(String::from),
        );
        let mut resolver = PointerResolver::new(root);
        for pointer in &pointers {
            let expected = root.pointer(pointer).map(|value| value.index);
            assert_eq!(
                resolver.resolve(pointer).map(|value| value.index),
                expected,
                "{pointer:?}"
            );
        }
        // Only `/big` is large enough to index, and it is indexed once.
        assert_eq!(resolver.objects.len(), 1);
    }
}
