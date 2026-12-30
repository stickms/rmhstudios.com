//! VTF textures (formats/vtf.ts). The types; the header parser and decoders are to be written.

#[derive(Clone, Debug, Default)]
pub struct VtfHeader {
    pub version: [u32; 2],
    pub header_size: u32,
    pub width: u32,
    pub height: u32,
    pub flags: u32,
    pub num_frames: u32,
    pub start_frame: u32,
    pub reflectivity: [f32; 3],
    pub bump_scale: f32,
    pub image_format: i32,
    pub num_mip_levels: u32,
    pub low_res_image_format: i32,
    pub low_res_image_width: u32,
    pub low_res_image_height: u32,
    pub depth: u32,
    pub resources: Vec<VtfResource>,
    /// 1, or 6 for a cubemap (7 for old ones with a sphere map).
    pub faces: u32,
    pub image_data_offset: usize,
    pub low_res_data_offset: usize,
}

#[derive(Clone, Debug, Default)]
pub struct VtfResource {
    pub kind: u32,
    pub tag: String,
    pub flags: u8,
    pub data: u32,
}

/// A decoded picture: RGBA8, rows from the top.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
