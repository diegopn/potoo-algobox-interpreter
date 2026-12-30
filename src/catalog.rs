// Contextual words used by the parser. These do not restrict identifiers.
macro_rules! language_catalog {
    (commands [$($command:ident => $word:literal),* $(,)?], functions [$($function:ident),* $(,)?]) => {
        #[allow(dead_code)]
        pub(crate) mod keyword {
            $(pub const $command: &str = $word;)*
            $(pub const $function: &str = stringify!($function);)*
            pub mod leading {
                $(pub const $command: &str = concat!(" ", $word);)*
                $(pub const $function: &str = concat!(" ", stringify!($function));)*
            }
            pub mod trailing {
                $(pub const $command: &str = concat!($word, " ");)*
                $(pub const $function: &str = concat!(stringify!($function), " ");)*
            }
            pub mod surrounded {
                $(pub const $command: &str = concat!(" ", $word, " ");)*
                $(pub const $function: &str = concat!(" ", stringify!($function), " ");)*
            }
        }
        /// Contextual commands and built-in names recognized by the language.
        pub const LANGUAGE_KEYWORDS: &[&str] = &[$($word,)* $(stringify!($function),)*];
    };
}

language_catalog!(
    commands [
        VARIABLES => "VARIABLES",
        EST_DU_TYPE => "EST_DU_TYPE",
        NOMBRE => "NOMBRE",
        CHAINE => "CHAINE",
        LISTE => "LISTE",
        DEBUT_ALGORITHME => "DEBUT_ALGORITHME",
        FIN_ALGORITHME => "FIN_ALGORITHME",
        PREND_LA_VALEUR => "PREND_LA_VALEUR",
        LIRE => "LIRE",
        AFFICHER => "AFFICHER",
        AFFICHER_STAR => "AFFICHER*",
        AFFICHERCALCUL => "AFFICHERCALCUL",
        AFFICHERCALCUL_STAR => "AFFICHERCALCUL*",
        SI => "SI",
        ALORS => "ALORS",
        DEBUT_SI => "DEBUT_SI",
        SINON => "SINON",
        DEBUT_SINON => "DEBUT_SINON",
        FIN_SI => "FIN_SI",
        POUR => "POUR",
        ALLANT_DE => "ALLANT_DE",
        A => "A",
        DEBUT_POUR => "DEBUT_POUR",
        FIN_POUR => "FIN_POUR",
        TANT_QUE => "TANT_QUE",
        FAIRE => "FAIRE",
        DEBUT_TANT_QUE => "DEBUT_TANT_QUE",
        FIN_TANT_QUE => "FIN_TANT_QUE",
        FONCTION => "FONCTION",
        VARIABLES_FONCTION => "VARIABLES_FONCTION",
        DEBUT_FONCTION => "DEBUT_FONCTION",
        FIN_FONCTION => "FIN_FONCTION",
        RENVOYER => "RENVOYER",
        APPELER_FONCTION => "APPELER_FONCTION",
        VRAI => "VRAI",
        FAUX => "FAUX",
        ET => "ET",
        OU => "OU",
        PAUSE => "PAUSE",
        TRACER_POINT => "TRACER_POINT",
        TRACER_SEGMENT => "TRACER_SEGMENT",
        EFFACER_GRAPHIQUE => "EFFACER_GRAPHIQUE",
        TRUE => "TRUE",
        FALSE => "FALSE",
        NON => "NON",
        NOT => "NOT",
    ],
    functions [
    ]
);

/// Words that cannot be used as variable names.
pub const RESERVED_WORDS: &[&str] = &[
    keyword::NOMBRE,
    keyword::CHAINE,
    keyword::LISTE,
    keyword::VARIABLES,
    keyword::SI,
    keyword::ALORS,
    keyword::SINON,
    keyword::POUR,
    keyword::TANT_QUE,
    keyword::VRAI,
    keyword::FAUX,
    keyword::DEBUT_ALGORITHME,
    keyword::FIN_ALGORITHME,
];

/// Names recognized by the interpreter.
macro_rules! function_catalog {
    (summary [$($summary:literal),* $(,)?], other [$($other:literal),* $(,)?]) => {
        pub(crate) const LIST_SUMMARY_FUNCTIONS: &[&str] = &[$($summary),*];
        /// Built-in functions, including host-provided F1.
        pub const BUILTIN_FUNCTIONS: &[&str] = &[$($other,)* $($summary,)*];
    };
}
function_catalog!(
    summary [
        "ALGOBOX_SOMME",
        "ALGOBOX_MOYENNE",
        "ALGOBOX_VARIANCE",
        "ALGOBOX_ECART_TYPE",
        "ALGOBOX_MEDIANE",
        "ALGOBOX_QUARTILE1",
        "ALGOBOX_QUARTILE3",
        "ALGOBOX_QUARTILE1_BIS",
        "ALGOBOX_QUARTILE3_BIS",
        "ALGOBOX_MINIMUM",
        "ALGOBOX_MAXIMUM",
        "ALGOBOX_POS_MINIMUM",
        "ALGOBOX_POS_MAXIMUM",
    ],
    other [
        "ABS",
        "ACOS",
        "ALGOBOX_ALEA_ENT",
        "ALGOBOX_ARRONDIR",
        "ALGOBOX_COEFF_BINOMIAL",
        "ALGOBOX_FACTORIELLE",
        "ALGOBOX_INVERSE_LOI_NORMALE",
        "ALGOBOX_INVERSE_LOI_NORMALE_CR",
        "ALGOBOX_LOI_BINOMIALE",
        "ALGOBOX_LOI_NORMALE",
        "ALGOBOX_LOI_NORMALE_CR",
        "ALGOBOX_NB_COMBINAISONS",
        "ASIN",
        "ATAN",
        "COS",
        "EXP",
        "F1",
        "FLOOR",
        "LOG",
        "MAX",
        "MIN",
        "PARSEFLOAT",
        "PARSEINT",
        "POW",
        "RANDOM",
        "ROUND",
        "SIN",
        "SQRT",
        "STRING.fromCharCode",
        "TAN",
    ]
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contextual_keywords_do_not_reserve_variable_names() {
        assert!(LANGUAGE_KEYWORDS.contains(&"AFFICHER"));
        assert!(!RESERVED_WORDS.contains(&"AFFICHER"));
        assert!(RESERVED_WORDS.contains(&"VARIABLES"));
    }
    #[test]
    fn catalogs_have_unique_names() {
        for names in [LANGUAGE_KEYWORDS, BUILTIN_FUNCTIONS, RESERVED_WORDS] {
            let unique: std::collections::HashSet<_> =
                names.iter().map(|name| name.to_ascii_uppercase()).collect();
            assert_eq!(unique.len(), names.len());
        }
    }
}

/// The graphics operation named by an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorGraphicsCommand {
    Point,
    Segment,
    Clear,
    Pause,
}

/// Classifies a command name using the same prefixes as the statement parser.
/// This does not validate arguments or color suffixes.
pub fn editor_graphics_command(name: &str) -> Option<EditorGraphicsCommand> {
    use keyword as kw;
    let starts = |prefix: &str| {
        name.get(..prefix.len())
            .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
    };
    if starts(kw::TRACER_POINT) {
        Some(EditorGraphicsCommand::Point)
    } else if starts(kw::TRACER_SEGMENT) {
        Some(EditorGraphicsCommand::Segment)
    } else if name.eq_ignore_ascii_case(kw::EFFACER_GRAPHIQUE) {
        Some(EditorGraphicsCommand::Clear)
    } else if name.eq_ignore_ascii_case(kw::PAUSE) {
        Some(EditorGraphicsCommand::Pause)
    } else {
        None
    }
}
