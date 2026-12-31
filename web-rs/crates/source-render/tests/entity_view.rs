use source_formats::bsp::parse_bsp;
use source_render::entities::model_asset::Peek;
use source_render::entity_view::EntityView;
use source_render::map_view::{MODEL_INDEX, MapView};
use source_render::particle_library::{INDEX, ParticleLibrary};
use source_render::particles::{Loaded, ParticleSource};
use std::sync::Arc;

#[test]
fn a_model_is_asked_for_after_the_index() {
    let bsp = parse_bsp(include_bytes!("../../source-formats/tests/data/random20.bsp")).unwrap();
    let mut map = MapView::new(Arc::new(bsp), None);
    let mut view = EntityView::new(&mut map);
    assert!(matches!(view.renderer.models.peek("models/a.mdl"), Peek::Loading));
    assert_eq!(view.wanted(), [MODEL_INDEX]);
    view.give(&mut map, MODEL_INDEX, Some(br#"{"models/a.mdl":{"glb":"a.glb"}}"#));
    assert_eq!(view.wanted(), ["mdl/a.glb"]);
    view.give(&mut map, "mdl/a.glb", None);
    assert_eq!(view.waiting(), 0);
    assert!(matches!(view.renderer.models.peek("models/a.mdl"), Peek::Absent));
    view.draw(&mut map);
}

#[test]
fn a_particle_system_comes_from_its_bundle() {
    let mut library = ParticleLibrary::default();
    assert!(matches!(library.create("x"), Loaded::Loading));
    assert_eq!(library.take_wanted(), [INDEX]);
    assert!(library.give(INDEX, Some(br#"{"v":1,"systems":{"x":"effects/x.json"}}"#)));
    assert!(matches!(library.create("x"), Loaded::Loading));
    assert_eq!(library.take_wanted(), ["particles/effects/x.json"]);
    let bundle = br#"{"id":1,"system":"x","schema":{},"materials":{},"systems":{"x":{"options":{},"material":null,
        "renderers":[],"initializers":[],"operators":[],"emitters":[],"forces":[],"constraints":[],"children":[]}}}"#;
    assert!(library.give("particles/effects/x.json", Some(bundle)));
    assert!(matches!(library.create("x"), Loaded::Ready(_)));
    assert!(matches!(library.create("y"), Loaded::Missing));
}
