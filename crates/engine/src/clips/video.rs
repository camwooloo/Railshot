//! Writes an MP4 file. On Windows the encoder that belongs to Windows does it (Media Foundation), so nothing has to come
//! along or be downloaded. On other systems, where Railshot is only worked on, it is `ffmpeg` if there is one.

use crate::render::Image;
use std::path::Path;

/// Bits a second. Enough for grass at 1280 x 720, and a clip stays small enough to send to friends.
const BITS: u32 = 7_000_000;

pub struct Video(inside::Writer);

impl Video {
    pub fn new(file: &Path, size: (u32, u32), rate: u32) -> Result<Self, String> {
        if size.0 % 2 == 1 || size.1 % 2 == 1 {
            return Err("the size of a video has to be even".into());
        }
        inside::Writer::new(file, size, rate).map(Self)
    }
    pub fn add(&mut self, i: &Image) -> Result<(), String> {
        self.0.add(&planes(i))
    }
    pub fn finish(self) -> Result<(), String> {
        self.0.finish()
    }
}

/// As encoders want it: brightness for every pixel, then colour for every four, by the rules for HD (BT.709).
fn planes(i: &Image) -> Vec<u8> {
    let (w, h) = (i.width as usize, i.height as usize);
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    out.extend(i.rgba.chunks_exact(4).map(|p| {
        let [r, g, b] = [p[0], p[1], p[2]].map(|v| v as u32);
        (16 + ((11966 * r + 40254 * g + 4064 * b + 32768) >> 16)) as u8
    }));
    for (a, b) in (0..h / 2).map(|y| (&i.rgba[y * 2 * w * 4..][..w * 4], &i.rgba[(y * 2 + 1) * w * 4..][..w * 4])) {
        for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
            let [r, g, b] = [0, 1, 2].map(|c| a[c] as i32 + a[c + 4] as i32 + b[c] as i32 + b[c + 4] as i32);
            let of = |v: i32| (128 + ((v + (1 << 17)) >> 18)).clamp(16, 240) as u8;
            out.extend([of(-6596 * r - 22189 * g + 28784 * b), of(28784 * r - 26145 * g - 2639 * b)]);
        }
    }
    out
}

#[cfg(windows)]
mod inside {
    use std::path::Path;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::HSTRING;

    pub struct Writer {
        writer: IMFSinkWriter,
        stream: u32,
        frame: i64,
        rate: i64,
    }

    impl Writer {
        pub fn new(file: &Path, size: (u32, u32), rate: u32) -> Result<Self, String> {
            let _ = std::fs::remove_file(file);
            // SAFETY: plain calls of Media Foundation, with objects that live as long as they are used.
            let made = unsafe {
                // The window may have chosen another kind before, which is fine too.
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(MF_VERSION, MFSTARTUP_LITE).and_then(|()| begin(file, size, rate))
            };
            let (writer, stream) = made.map_err(|e| format!("Windows can't write a video here: {}", e.message()))?;
            Ok(Self { writer, stream, frame: 0, rate: rate as i64 })
        }

        pub fn add(&mut self, nv12: &[u8]) -> Result<(), String> {
            // Each from its own begin to the next one, so that nothing adds up.
            let at = |i: i64| i * 10_000_000 / self.rate;
            let (from, to) = (at(self.frame), at(self.frame + 1));
            self.frame += 1;
            // SAFETY: the buffer is as long as it was asked for, and is unlocked again before it is used.
            let sent = unsafe { send(&self.writer, self.stream, nv12, from, to - from) };
            sent.map_err(|e| format!("a picture of the video could not be written: {}", e.message()))
        }

        pub fn finish(self) -> Result<(), String> {
            // SAFETY: nothing else uses the writer.
            unsafe { self.writer.Finalize() }.map_err(|e| format!("the video could not be finished: {}", e.message()))
        }
    }

    unsafe fn begin(file: &Path, size: (u32, u32), rate: u32) -> windows::core::Result<(IMFSinkWriter, u32)> {
        let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
        unsafe {
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(file.as_os_str()), None, None)?;
            let kind = |format: &windows::core::GUID| -> windows::core::Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, format)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, pair(size.0, size.1))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pair(rate, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let out = kind(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, super::BITS)?;
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            let stream = writer.AddStream(&out)?;
            let given = kind(&MFVideoFormat_NV12)?;
            given.SetUINT32(&MF_MT_DEFAULT_STRIDE, size.0)?;
            writer.SetInputMediaType(stream, &given, None)?;
            writer.BeginWriting()?;
            Ok((writer, stream))
        }
    }

    unsafe fn send(writer: &IMFSinkWriter, stream: u32, nv12: &[u8], at: i64, long: i64) -> windows::core::Result<()> {
        unsafe {
            let buffer = MFCreateMemoryBuffer(nv12.len() as u32)?;
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), to, nv12.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(nv12.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(at)?;
            sample.SetSampleDuration(long)?;
            writer.WriteSample(stream, &sample)
        }
    }
}

#[cfg(not(windows))]
mod inside {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};

    pub struct Writer(Child);

    impl Writer {
        pub fn new(file: &Path, size: (u32, u32), rate: u32) -> Result<Self, String> {
            let mut c = Command::new("ffmpeg");
            c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "nv12", "-colorspace", "bt709", "-color_range", "tv", "-s", &format!("{}x{}", size.0, size.1), "-r", &rate.to_string(), "-i", "-"]);
            c.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-b:v", &super::BITS.to_string(), "-movflags", "+faststart"]).arg(file);
            c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(Self).map_err(|e| format!("ffmpeg could not be started: {e}"))
        }
        pub fn add(&mut self, nv12: &[u8]) -> Result<(), String> {
            self.0.stdin.as_mut().ok_or("ffmpeg has ended")?.write_all(nv12).map_err(|e| format!("ffmpeg: {e}"))
        }
        pub fn finish(mut self) -> Result<(), String> {
            drop(self.0.stdin.take());
            let end = self.0.wait().map_err(|e| e.to_string())?;
            end.success().then_some(()).ok_or("ffmpeg could not finish the video".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_those_of_hd_video() {
        let of = |c: [u8; 4]| { let p = planes(&Image { width: 2, height: 2, rgba: c.repeat(4) }); [p[0], p[4], p[5]] };
        assert_eq!(of([0, 0, 0, 255]), [16, 128, 128]);
        assert_eq!(of([255, 255, 255, 255]), [235, 128, 128]);
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(near(of([255, 0, 0, 255]), [63, 102, 240]), "{:?}", of([255, 0, 0, 255]));
        assert!(near(of([0, 0, 255, 255]), [32, 240, 118]), "{:?}", of([0, 0, 255, 255]));
    }

    /// With Windows' own encoder on Windows. Set CLIP_VIDEO to keep the file and look at it.
    #[cfg(not(windows))]
    fn first_picture(file: &std::path::Path) -> Vec<u8> {
        std::process::Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(file).args(["-frames:v", "1", "-pix_fmt", "nv12", "-f", "rawvideo", "-"]).output().unwrap().stdout
    }

    #[cfg(windows)]
    fn first_picture(file: &std::path::Path) -> Vec<u8> {
        use windows::Win32::Media::MediaFoundation::*;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        // SAFETY: plain calls of Media Foundation, and the buffer is as long as it says.
        unsafe {
            let reader = MFCreateSourceReaderFromURL(&windows::core::HSTRING::from(file.as_os_str()), None).unwrap();
            let kind = MFCreateMediaType().unwrap();
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
            kind.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).unwrap();
            reader.SetCurrentMediaType(stream, None, &kind).unwrap();
            for _ in 0..50 {
                let (mut flags, mut sample) = (0, None);
                reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample)).unwrap();
                let Some(sample) = sample else { continue };
                let buffer = sample.ConvertToContiguousBuffer().unwrap();
                let (mut from, mut long) = (std::ptr::null_mut(), 0);
                buffer.Lock(&mut from, None, Some(&mut long)).unwrap();
                let all = std::slice::from_raw_parts(from, long as usize).to_vec();
                buffer.Unlock().unwrap();
                return all;
            }
        }
        panic!("there is no picture in the video");
    }

    #[test]
    fn a_video_is_written() {
        if cfg!(not(windows)) && std::process::Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let kept = std::env::var_os("CLIP_VIDEO").map(std::path::PathBuf::from);
        let file = kept.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("railshot-video-{}.mp4", std::process::id())));
        let (w, h) = (640, 360);
        let mut v = Video::new(&file, (w, h), 30).unwrap();
        for f in 0..45u32 {
            // White above, red at the left, blue at the right, and a white bar that moves.
            let rgba = (0..h).flat_map(|y| (0..w).flat_map(move |x| if y < 40 || x / 20 == f % 32 { [255; 4] } else if x < w / 2 { [200, 30, 30, 255] } else { [30, 30, 200, 255] })).collect();
            v.add(&Image { width: w, height: h, rgba }).unwrap();
        }
        v.finish().unwrap();
        let bytes = std::fs::read(&file).unwrap();
        assert!(bytes.len() > 2000 && &bytes[4..8] == b"ftyp", "{} bytes", bytes.len());
        let has = |what: &[u8]| bytes.windows(what.len()).any(|w| w == what);
        assert!(has(b"moov") && has(b"avc1") && has(b"mdat"));
        // What a player would show: the right way up, in the right colours.
        let first = first_picture(&file);
        let (w, rows) = (w as usize, first.len() / w as usize * 2 / 3);
        let near = |at: usize, v: i32| assert!((first[at] as i32 - v).abs() < 12, "{} instead of {v}, {rows} rows", first[at]);
        for (x, y, light) in [(300, 16, 235), (300, 200, 73), (500, 200, 52), (300, 340, 73)] {
            near(y * w + x, light);
        }
        let colours = (rows + 100) * w;
        for (x, blue, red) in [(200, 111, 203), (500, 203, 121)] {
            near(colours + x, blue);
            near(colours + x + 1, red);
        }
        if kept.is_none() {
            let _ = std::fs::remove_file(file);
        }
    }
}
