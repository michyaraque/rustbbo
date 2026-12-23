use naga::back::glsl;
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{AddressSpace, Binding, Module, ShaderStage, TypeInner};
use render::least_limits;

const SHADERS: [(&str, &str); 5] = [
    ("quads", include_str!("../src/shader.wgsl")),
    ("compose", include_str!("../src/compose.wgsl")),
    ("scene", include_str!("../src/scene.wgsl")),
    ("zoom proxy", include_str!("../src/zoom_proxy.wgsl")),
    ("canvas", include_str!("../src/canvas.wgsl")),
];
const OLDEST: [glsl::Version; 3] = [glsl::Version::new_gles(300), glsl::Version::Desktop(330), glsl::Version::Desktop(420)];

fn checked(name: &str, source: &str) -> (Module, ModuleInfo) {
    let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    (module, info)
}

fn locations(module: &Module, ty: naga::Handle<naga::Type>) -> usize {
    match &module.types[ty].inner {
        TypeInner::Struct { members, .. } => members.iter().filter(|m| matches!(m.binding, Some(Binding::Location { .. }))).count(),
        _ => 0,
    }
}

#[test]
fn every_shader_can_be_written_for_the_oldest_opengl() {
    for (name, source) in SHADERS {
        let (module, info) = checked(name, source);
        for (version, entry) in OLDEST.into_iter().flat_map(|version| module.entry_points.iter().map(move |entry| (version, entry))) {
            let options = glsl::Options { version, ..glsl::Options::default() };
            let pipeline = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
            let mut out = String::new();
            let written = glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default())
                .and_then(|mut writer| writer.write());
            assert!(written.is_ok(), "{name} {} for {version:?}: {:?}", entry.name, written.err());
        }
    }
}

#[test]
fn every_shader_fits_the_limits_that_are_asked_for() {
    let limits = least_limits(wgpu::Limits::downlevel_webgl2_defaults());
    assert!(limits.check_limits(&wgpu::Limits::downlevel_webgl2_defaults()), "more is asked for than OpenGL ES 3.0 gives");
    for (name, source) in SHADERS {
        let (module, _) = checked(name, source);
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).expect("types with a size");
        for (_, variable) in module.global_variables.iter() {
            assert!(!matches!(variable.space, AddressSpace::Storage { .. } | AddressSpace::Immediate), "{name}: {variable:?}");
            if variable.space == AddressSpace::Uniform {
                assert!(u64::from(layouter[variable.ty].size) <= limits.max_uniform_buffer_binding_size, "{name}: {variable:?}");
            }
        }
        for entry in &module.entry_points {
            assert_ne!(entry.stage, ShaderStage::Compute, "{name}");
            let inputs: usize = entry.function.arguments.iter().map(|argument| locations(&module, argument.ty)).sum();
            let outputs = entry.function.result.as_ref().map_or(0, |result| locations(&module, result.ty));
            if entry.stage == ShaderStage::Vertex {
                assert!(inputs <= limits.max_vertex_attributes as usize, "{name} {}", entry.name);
                assert!(outputs <= limits.max_inter_stage_shader_variables as usize, "{name} {}", entry.name);
            }
        }
    }
}
