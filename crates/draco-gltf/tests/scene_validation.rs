use draco_gltf::{parse, ValidationProfile};

fn check(json: &str, profile: ValidationProfile, strict_ok: bool) {
    let result = parse(json.as_bytes(), profile);
    assert_eq!(
        result.is_ok(),
        strict_ok || !cfg!(feature = "strict-validation"),
        "{json}: {:?}",
        result.err()
    );
}

fn scene(fields: &str, strict_ok: bool) {
    for (version, profile) in [
        ("2.0", ValidationProfile::Gltf20),
        ("2.1", ValidationProfile::Gltf21Draft),
    ] {
        check(
            &format!(r#"{{"asset":{{"version":"{version}"}},{fields}}}"#),
            profile,
            strict_ok,
        );
    }
}

#[test]
fn matrix_excludes_each_trs_property() {
    let matrix = r#""matrix":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]"#;
    scene(&format!(r#""nodes":[{{{matrix}}}]"#), true);
    for trs in [
        r#""translation":[0,0,0]"#,
        r#""scale":[1,1,1]"#,
        r#""rotation":[0,0,0,1]"#,
    ] {
        scene(&format!(r#""nodes":[{{{trs}}}]"#), true);
        scene(&format!(r#""nodes":[{{{matrix},{trs}}}]"#), false);
    }
}

#[test]
fn children_must_be_an_array_if_present() {
    scene(r#""nodes":[{"children":[1]},{}]"#, true);
    scene(r#""nodes":[{"children":0}]"#, false);
    scene(r#""nodes":[{"children":null}]"#, false);
}

#[test]
fn scene_roots_must_be_an_array_if_present() {
    scene(r#""nodes":[{}],"scenes":[{},{"nodes":[0]}]"#, true);
    scene(r#""scenes":[{"nodes":"0"}]"#, false);
    scene(r#""scenes":[{"nodes":null}]"#, false);
}

#[test]
fn primitive_requires_an_attributes_object() {
    scene(r#""meshes":[{"primitives":[{"mode":4}]}]"#, false);
    scene(r#""meshes":[{"primitives":[{"attributes":{}}]}]"#, false);
    // Basic validation already checks the type when the field is present.
    let wrong_type =
        br#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"attributes":[]}]}]}"#;
    assert!(parse(wrong_type, ValidationProfile::Gltf20).is_err());
}

#[test]
fn thumbnail_depends_on_the_asset_version() {
    let legacy = r#"{"asset":{"version":"2.0","thumbnail":0}}"#;
    check(legacy, ValidationProfile::Gltf20, true);
    check(legacy, ValidationProfile::Gltf21Draft, true);
    check(
        r#"{"asset":{"version":"2.1","thumbnail":0}}"#,
        ValidationProfile::Gltf21Draft,
        false,
    );
}

fn animation(targets: &[&str]) -> String {
    let channels = targets
        .iter()
        .map(|target| format!(r#"{{"sampler":0,"target":{target}}}"#))
        .collect::<Vec<_>>()
        .join(",");
    format!(r#"{{"samplers":[{{"input":0,"output":1}}],"channels":[{channels}]}}"#)
}

fn animations(clips: &[String], strict_ok: bool) {
    let list = clips.join(",");
    scene(
        &format!(
            r#""extensionsUsed":["KHR_animation_pointer"],"nodes":[{{"translation":[0,0,0]}},{{}}],
        "accessors":[{{"type":"SCALAR","componentType":5126,"count":1,"min":[0],"max":[0]}},
                     {{"type":"VEC3","componentType":5126,"count":1}}],
        "animations":[{list}]"#
        ),
        strict_ok,
    );
}

const TRANSLATION: &str = r#"{"node":0,"path":"translation"}"#;
const POINTER: &str = r#"{"path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/nodes/0/translation"}}}"#;

#[test]
fn targets_are_unique_per_animation_and_property() {
    animations(
        &[animation(&[TRANSLATION]), animation(&[TRANSLATION])],
        true,
    );
    animations(
        &[animation(&[
            TRANSLATION,
            r#"{"node":1,"path":"translation"}"#,
            r#"{"node":0,"path":"scale"}"#,
        ])],
        true,
    );
    let ignored = r#"{"path":"translation"}"#;
    animations(&[animation(&[ignored, ignored])], true);
    animations(&[animation(&[TRANSLATION, TRANSLATION])], false);
}

#[test]
fn pointer_and_node_channels_can_address_the_same_property() {
    animations(&[animation(&[POINTER])], true);
    animations(&[animation(&[POINTER, TRANSLATION])], false);
    animations(&[animation(&[TRANSLATION, POINTER])], false);
    animations(&[animation(&[POINTER, POINTER])], false);
}

#[test]
fn animation_pointer_requires_a_string() {
    for invalid in ["{}", r#"{"pointer":42}"#, r#"{"pointer":null}"#] {
        let target =
            format!(r#"{{"path":"pointer","extensions":{{"KHR_animation_pointer":{invalid}}}}}"#);
        animations(&[animation(&[&target])], false);
    }
}

#[test]
fn pointer_identity_includes_the_whole_path() {
    let color = r#"{"path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/materials/0/emissiveFactor"}}}"#;
    let other = color.replace("/materials/0", "/materials/1");
    let clip = |targets: &[&str]| {
        format!(
            r#""extensionsUsed":["KHR_animation_pointer"],
            "materials":[{{"emissiveFactor":[0,0,0]}},{{"emissiveFactor":[0,0,0]}}],
            "accessors":[{{"type":"SCALAR","componentType":5126,"count":1,"min":[0],"max":[0]}},
                         {{"type":"VEC3","componentType":5126,"count":1}}],
            "animations":[{}]"#,
            animation(targets)
        )
    };
    scene(&clip(&[color, &other]), true);
    scene(&clip(&[color, color]), false);
}

#[test]
fn only_promoted_visibility_is_a_core_target() {
    let visible = r#"{"node":0,"path":"visible"}"#;
    let clip = animation(&[visible, visible])
        .replace(r#""output":1"#, r#""output":1,"interpolation":"STEP""#);
    for (minimum, ok) in [("", true), (r#","minVersion":"2.1""#, false)] {
        let json = format!(
            r#"{{"asset":{{"version":"2.1"{minimum}}},"nodes":[{{"visible":true}}],
            "accessors":[{{"type":"SCALAR","componentType":5126,"count":1,"min":[0],"max":[0]}},
                         {{"type":"SCALAR","componentType":5121,"count":1}}],
            "animations":[{clip}]}}"#
        );
        check(&json, ValidationProfile::Gltf21Draft, ok);
    }
}
