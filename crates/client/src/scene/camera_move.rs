use glam::DVec3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraMove {
    By { dx: f32, dy: f32 },
    To(DVec3),
    Scale(f32),
    Reset,
}
