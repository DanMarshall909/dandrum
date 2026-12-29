use super::{CutPlace, FilterAdjustment, SaturatePlace, SaturationShape};

fn parsed(yaml: &str) -> Result<Vec<FilterAdjustment>, String> {
    FilterAdjustment::parse_list(&serde_yaml::from_str(yaml).expect("the test's YAML is valid"))
}

#[test]
fn every_type_reads_its_own_settings_and_neutral_defaults() {
    let name = |name: &str| name.to_string();
    let all = parsed(
        "- { name: a, type: saturate, at: stages, shape: diode, amount: 0.3, bias: -0.2 }
- { name: b, type: saturate, at: output }
- { name: c, type: low_cut, at: feedback, frequency: 120 }
- { name: d, type: low_cut, at: input }
- { name: e, type: high_cut, at: output }
- { name: f, type: bass_compensation, amount: 0.5 }
- { name: g, type: bass_compensation }",
    );
    assert_eq!(
        all,
        Ok(vec![
            FilterAdjustment::Saturate {
                name: name("a"),
                at: SaturatePlace::Stages,
                shape: SaturationShape::Diode,
                amount: 0.3,
                bias: -0.2,
            },
            FilterAdjustment::Saturate {
                name: name("b"),
                at: SaturatePlace::Output,
                shape: SaturationShape::Smooth,
                amount: 0.0,
                bias: 0.0,
            },
            FilterAdjustment::LowCut {
                name: name("c"),
                at: CutPlace::Feedback,
                frequency: 120.0,
            },
            FilterAdjustment::LowCut {
                name: name("d"),
                at: CutPlace::Input,
                frequency: 20.0,
            },
            FilterAdjustment::HighCut {
                name: name("e"),
                at: CutPlace::Output,
                frequency: 20_000.0,
            },
            FilterAdjustment::BassCompensation {
                name: name("f"),
                amount: 0.5,
            },
            FilterAdjustment::BassCompensation {
                name: name("g"),
                amount: 0.0,
            },
        ]),
        "because each type has its own settings, and those left out change nothing"
    );
}

#[test]
fn a_wrong_adjustment_is_named_with_what_is_wrong() {
    let nine = "- { name: a, type: low_cut, at: input }\n".repeat(9);
    for (yaml, expected) in [
        ("text", "must be a list"),
        (nine.as_str(), "at most 8 adjustments, not 9"),
        (
            "- { name: ok, type: low_cut, at: input }\n- { name: a, type: wobble }",
            "filter adjustment 2: unknown variant `wobble`",
        ),
        (
            "- { name: a, type: low_cut, at: stages }",
            "unknown variant `stages`",
        ),
        ("- { name: a, type: low_cut }", "missing field `at`"),
        (
            "- { name: a, type: low_cut, at: input, amount: 1 }",
            "unknown field `amount`",
        ),
        (
            "- { name: a, type: bass_compensation, at: input }",
            "unknown field `at`",
        ),
        ("- { name: a.b, type: bass_compensation }", "name 'a.b'"),
        ("- { name: '', type: bass_compensation }", "name ''"),
        (
            "- { name: a, type: bass_compensation, amount: 1.5 }",
            "'a' is 1.5, outside 0 to 1",
        ),
        (
            "- { name: a, type: saturate, at: input, bias: -2 }",
            "'a_bias' is -2, outside -1 to 1",
        ),
        (
            "- { name: a, type: high_cut, at: input, frequency: .nan }",
            "'a' is NaN, outside 20 to 20000",
        ),
    ] {
        let error = parsed(yaml).expect_err("because the list is wrong");
        assert!(
            error.contains(expected),
            "because the author must see what to fix: '{error}' should contain '{expected}'"
        );
    }
}
