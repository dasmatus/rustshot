use rustshot::{Color, Frame, Instance, Material, Mesh, Transform, Vec3, World};

#[test]
fn cpu_rasterizer_draws_a_solid_and_is_deterministic() {
    let mut world = World::new();
    world.camera.eye = Vec3::new(0.0, 0.4, 3.2);
    world.push(Instance {
        mesh: Mesh::cube(),
        transform: Transform {
            translation: Vec3::ZERO,
            rotation: Vec3::new(0.4, 0.7, 0.1),
            scale: Vec3::new(0.8, 0.8, 0.8),
        },
        material: Material::matte(Color::rgb(255, 151, 76)),
    });

    let mut a = Frame::filled(160, 90, Color::rgb(16, 18, 21)).expect("a");
    let mut b = Frame::filled(160, 90, Color::rgb(16, 18, 21)).expect("b");
    world.render(&mut a).expect("render a");
    world.render(&mut b).expect("render b");
    assert_eq!(a.pixels(), b.pixels());

    let lit = a
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] > 40 || px[1] > 40)
        .count();
    assert!(lit > 80, "expected a visible solid, lit pixels={lit}");
}

#[test]
fn sphere_mesh_has_triangles() {
    let mesh = Mesh::sphere(8, 12).expect("sphere");
    assert!(!mesh.vertices.is_empty());
    assert_eq!(mesh.indices.len() % 3, 0);
}
