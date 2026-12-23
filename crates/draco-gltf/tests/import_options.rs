use std::path::Path;

use draco_gltf::{import_slice_with_options, Error, GltfError, ImportOptions, ValidationProfile};

#[test]
fn resolver_replaces_filesystem_and_validation_precedes_resolution() {
    let calls = std::cell::Cell::new(0);
    let resolver = |uri: &str| {
        calls.set(calls.get() + 1);
        assert_eq!(uri, "private.bin");
        Ok(vec![42])
    };
    let mut options = ImportOptions {
        resolver: Some(&resolver),
        profile: ValidationProfile::Gltf20,
        ..ImportOptions::confined_to(Path::new("unused"))
    };
    let bytes = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":1,"uri":"private.bin"}]}"#;
    assert_eq!(
        import_slice_with_options(bytes, &options)
            .unwrap()
            .resources
            .buffers[0],
        [42]
    );
    assert!(matches!(
        import_slice_with_options(b"{", &options),
        Err(Error::Json(_))
    ));
    assert!(matches!(
        import_slice_with_options(br#"{"asset":{"version":"2.1"}}"#, &options),
        Err(Error::Validation(_))
    ));
    let invalid = br#"{"asset":{"version":"2.0"},"scene":9,"buffers":[{"byteLength":1,"uri":"private.bin"}]}"#;
    let result = import_slice_with_options(invalid, &options);
    #[cfg(feature = "strict-validation")]
    assert!(matches!(result, Err(Error::Validation(_))));
    #[cfg(not(feature = "strict-validation"))]
    assert!(result.is_ok());

    assert_eq!(
        calls.get(),
        if cfg!(feature = "strict-validation") {
            1
        } else {
            2
        }
    );
    let deny = |_: &str| Err(GltfError::ExternalResourceDenied("private".into()));
    options.resolver = Some(&deny);
    assert!(matches!(import_slice_with_options(bytes, &options),
        Err(Error::Container(GltfError::ExternalResourceDenied(ref name))) if name == "private"));
}
