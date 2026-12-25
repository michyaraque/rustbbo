use std::task::{Context, Poll, Waker};

const SOFTWARE_NAMES: [&str; 5] = ["llvmpipe", "softpipe", "swrast", "software rasterizer", "swiftshader"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hardware {
    Card,
    Software,
}

impl Hardware {
    pub fn of(info: &wgpu::AdapterInfo) -> Self {
        let name = info.name.to_lowercase();
        let software = info.device_type == wgpu::DeviceType::Cpu || SOFTWARE_NAMES.iter().any(|known| name.contains(known));
        if software { Self::Software } else { Self::Card }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lights {
    Supported,
    Missing,
}

impl Lights {
    pub fn of(adapter: &wgpu::Adapter) -> Self {
        let offered = adapter.get_texture_format_features(crate::lighting::POSITIONS);
        let usages = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let flags = wgpu::TextureFormatFeatureFlags::BLENDABLE | wgpu::TextureFormatFeatureFlags::FILTERABLE;
        if offered.allowed_usages.contains(usages) && offered.flags.contains(flags) { Self::Supported } else { Self::Missing }
    }
}

pub fn settled<T>(answer: impl Future<Output = T>) -> Option<T> {
    match std::pin::pin!(answer).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

pub fn instance_request(backends: wgpu::Backends) -> wgpu::InstanceDescriptor {
    // Checking indirect draws, which are never used here, needs compute shaders that OpenGL before 4.3 does not have.
    let flags = wgpu::InstanceFlags::default() - wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL;
    wgpu::InstanceDescriptor { backends, flags, ..wgpu::InstanceDescriptor::new_without_display_handle() }
}

pub fn least_limits(offered: wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits::downlevel_webgl2_defaults().using_resolution(offered)
}

pub fn device_request(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    let waits_for_queries = !adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::NONBLOCKING_QUERY_RESOLVE);
    let timestamps = if waits_for_queries { wgpu::Features::empty() } else { wgpu::Features::TIMESTAMP_QUERY };
    wgpu::DeviceDescriptor {
        required_features: adapter.features() & timestamps,
        required_limits: least_limits(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, device_type: wgpu::DeviceType, backend: wgpu::Backend) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo { name: name.into(), ..wgpu::AdapterInfo::new(device_type, backend) }
    }

    #[test]
    fn a_processor_is_known_by_its_type_or_its_name() {
        let hardware = |name, kind| Hardware::of(&info(name, kind, wgpu::Backend::Gl));
        assert_eq!(hardware("llvmpipe (LLVM 21.1, 128 bits)", wgpu::DeviceType::Cpu), Hardware::Software);
        assert_eq!(hardware("softpipe", wgpu::DeviceType::Other), Hardware::Software);
        assert_eq!(hardware("Mesa Intel(R) HD Graphics (BYT)", wgpu::DeviceType::IntegratedGpu), Hardware::Card);
        assert_eq!(hardware("NV137", wgpu::DeviceType::Other), Hardware::Card);
    }
}
