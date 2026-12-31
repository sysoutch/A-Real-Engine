//! Buffers that start with something in them.

use wgpu::util::BufferInitDescriptor;

/// Puts other contents into a buffer if it can take them, else into a new one. For what changes in many pictures: to
/// make a buffer takes longer than to write into one.
pub(super) fn refill(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    old: Option<wgpu::Buffer>,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let writable = wgpu::BufferUsages::COPY_DST;
    let fits = |old: &wgpu::Buffer| {
        !contents.is_empty()
            && old.size() == contents.len() as u64
            && old.usage().contains(writable)
    };
    if let Some(old) = old.filter(fits) {
        queue.write_buffer(&old, 0, contents);
        return old;
    }
    device.create_filled_buffer(&BufferInitDescriptor {
        label: Some("what changes"),
        contents,
        usage: usage | writable,
    })
}

pub(super) trait Filled {
    /// Like `create_buffer_init` of wgpu, which ends the program when the graphics
    /// card is gone. This one gives a buffer that is as useless as the card.
    fn create_filled_buffer(&self, about: &BufferInitDescriptor) -> wgpu::Buffer;
}

impl Filled for wgpu::Device {
    fn create_filled_buffer(&self, about: &BufferInitDescriptor) -> wgpu::Buffer {
        let length = about.contents.len();
        let buffer = self.create_buffer(&wgpu::BufferDescriptor {
            label: about.label,
            size: (length as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT),
            usage: about.usage,
            mapped_at_creation: length > 0,
        });
        if length > 0 {
            if let Ok(mut place) = buffer.get_mapped_range_mut(..) {
                place.slice(..length).copy_from_slice(about.contents);
            }
            buffer.unmap();
        }
        buffer
    }
}
