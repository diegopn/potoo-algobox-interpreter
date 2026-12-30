/// A construct identified by the native parser for source presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorConstruct {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    Assignment,
    Call,
    MethodCall,
    Import,
    Input,
    Output,
    Decision,
    Loop,
    Return,
    Unrecognized,
    Other,
}

/// An inclusive array dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorDimension {
    pub lower_bound: Option<i64>,
    pub upper_bound: Option<i64>,
}

/// A declaration or parameter in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSymbol {
    pub name: String,
    pub type_name: String,
    pub is_constant: bool,
    pub by_reference: bool,
    pub dimensions: Vec<EditorDimension>,
    pub initializer: Option<String>,
}

impl EditorSymbol {
    fn new(name: String, type_name: String) -> Self {
        Self {
            name,
            type_name,
            is_constant: false,
            by_reference: false,
            dimensions: Vec::new(),
            initializer: None,
        }
    }
}

/// A call and its arguments in their original spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorCall {
    pub receiver: Option<String>,
    pub member: String,
    pub arguments: Vec<String>,
    pub library: Option<String>,
}

impl EditorCall {
    fn from_parts((member, arguments): (String, Vec<String>)) -> Self {
        Self {
            receiver: None,
            member,
            arguments,
            library: None,
        }
    }
}

/// Native syntax facts for a physical source line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLine {
    pub line: usize,
    pub column: usize,
    pub construct: EditorConstruct,
    pub name: Option<String>,
    pub return_type: Option<String>,
    pub parameters: Vec<EditorSymbol>,
    pub variables: Vec<EditorSymbol>,
    pub call: Option<EditorCall>,
}

/// Inspect a line using the native parser. Cancellation or an unrecognized
/// line returns `None`.
pub fn editor_analysis(
    source: &str,
    line: usize,
    cancelled: &dyn Fn() -> bool,
) -> Option<EditorLine> {
    if cancelled() || line == 0 {
        return None;
    }
    let raw = source.lines().nth(line - 1)?;
    let mut body = raw.trim();
    if let Some((prefix, rest)) = body.split_once(": ")
        && !prefix.is_empty()
        && prefix.chars().all(|c| c.is_ascii_digit())
    {
        body = rest;
    }
    let column = if body.is_empty() {
        1
    } else {
        raw[..body.as_ptr() as usize - raw.as_ptr() as usize]
            .chars()
            .count()
            + 1
    };
    let info = crate::source_info(source, line)?;
    if cancelled() {
        return None;
    }
    let construct = match info.construct {
        crate::SourceConstruct::Program => EditorConstruct::Program,
        crate::SourceConstruct::Function => EditorConstruct::Function,
        crate::SourceConstruct::VariableDeclaration => EditorConstruct::VariableDeclaration,
        crate::SourceConstruct::Assignment => EditorConstruct::Assignment,
        crate::SourceConstruct::Call => EditorConstruct::Call,
        crate::SourceConstruct::Input => EditorConstruct::Input,
        crate::SourceConstruct::Output => EditorConstruct::Output,
        crate::SourceConstruct::Decision => EditorConstruct::Decision,
        crate::SourceConstruct::Loop => EditorConstruct::Loop,
        crate::SourceConstruct::Return => EditorConstruct::Return,
    };
    let symbol = |item: crate::SourceSymbol| EditorSymbol::new(item.name, item.type_name);
    let call = matches!(construct, EditorConstruct::Call | EditorConstruct::Input)
        .then(|| crate::call_at(source, line, column))
        .flatten()
        .map(EditorCall::from_parts)
        .or_else(|| {
            if construct == EditorConstruct::Call {
                info.name
                    .clone()
                    .map(|member| EditorCall::from_parts((member, Vec::new())))
            } else {
                None
            }
        });
    let result = EditorLine {
        line,
        column,
        construct,
        name: info.name,
        return_type: None,
        parameters: info.parameters.into_iter().map(symbol).collect(),
        variables: info.variables.into_iter().map(symbol).collect(),
        call,
    };
    (!cancelled()).then_some(result)
}
