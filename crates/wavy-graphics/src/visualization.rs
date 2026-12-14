use wavy_core::{Result, VisualizationContext, VisualizationKind};

/// GPU-backed visualization interface implemented by all six visualization modes.
pub trait Visualization: Send {
    fn kind(&self) -> VisualizationKind;
    fn name(&self) -> &'static str;
    fn init(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<()>;
    fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &VisualizationContext<'_>,
    );
    fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>);
    fn resize(&mut self, _device: &wgpu::Device, _width: u32, _height: u32) {}
    fn cleanup(&mut self) {}
}
