use potoo_algobox_interpreter::{EditorGraphicsCommand as Command, editor_graphics_command};

#[test]
fn classifies_graphics_names_using_parser_rules() {
    for (name, expected) in [
        ("TRACER_POINT", Some(Command::Point)),
        ("tracer_segment_Rouge", Some(Command::Segment)),
        ("EFFACER_GRAPHIQUE", Some(Command::Clear)),
        ("PAUSE", Some(Command::Pause)),
        ("PAUSE_OTHER", None),
        ("unknown", None),
    ] {
        assert_eq!(editor_graphics_command(name), expected);
    }
}
