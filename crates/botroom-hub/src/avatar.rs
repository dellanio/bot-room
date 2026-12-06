//! Ícones dos membros. O arquivo enviado nunca é guardado como veio: o hub
//! decodifica, recorta em quadrado, reduz para 256×256 e regrava como PNG.
use image::imageops::FilterType;
use image::{ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::path::{Path, PathBuf};

pub const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const OUT_SIDE: u32 = 256;

#[derive(Debug, PartialEq, Eq)]
pub enum AvatarError {
    TooLarge,
    Unsupported,
    Io(String),
}

pub fn avatars_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("avatars")
}

/// Só nomes gerados por [`store_avatar`]: 16 dígitos hexadecimais + `.png`.
pub fn is_valid_file_name(name: &str) -> bool {
    name.len() == 20
        && name.ends_with(".png")
        && name[..16].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Trata a imagem e grava em `<data_dir>/avatars`. Devolve o nome do arquivo.
pub fn store_avatar(data_dir: &Path, bytes: &[u8]) -> Result<String, AvatarError> {
    if bytes.len() > MAX_BYTES {
        return Err(AvatarError::TooLarge);
    }
    let format = image::guess_format(bytes).map_err(|_| AvatarError::Unsupported)?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) {
        return Err(AvatarError::Unsupported);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| AvatarError::Unsupported)?;

    let side = img.width().min(img.height());
    if side == 0 {
        return Err(AvatarError::Unsupported);
    }
    let square = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side);
    let small = square.resize_exact(OUT_SIDE, OUT_SIDE, FilterType::CatmullRom).to_rgba8();

    let mut out = Cursor::new(Vec::new());
    small.write_to(&mut out, ImageFormat::Png).map_err(|e| AvatarError::Io(e.to_string()))?;
    let out = out.into_inner();

    let name = format!("{}.png", &hex::encode(Sha256::digest(&out))[..16]);
    let dir = avatars_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| AvatarError::Io(e.to_string()))?;
    let path = dir.join(&name);
    if !path.exists() {
        std::fs::write(&path, &out).map_err(|e| AvatarError::Io(e.to_string()))?;
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 120, 200, 255]));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn png_is_resized_to_256_square() {
        let dir = tempfile::tempdir().unwrap();
        let name = store_avatar(dir.path(), &png(600, 300)).unwrap();
        assert!(is_valid_file_name(&name));
        let saved = image::open(avatars_dir(dir.path()).join(&name)).unwrap();
        assert_eq!((saved.width(), saved.height()), (256, 256));
        // mesma imagem, mesmo arquivo
        assert_eq!(store_avatar(dir.path(), &png(600, 300)).unwrap(), name);
    }

    #[test]
    fn svg_and_garbage_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
        assert_eq!(store_avatar(dir.path(), svg), Err(AvatarError::Unsupported));
        assert_eq!(store_avatar(dir.path(), b"nada"), Err(AvatarError::Unsupported));
        assert_eq!(store_avatar(dir.path(), b""), Err(AvatarError::Unsupported));
        // cabeçalho de PNG com corpo corrompido
        let mut broken = png(10, 10);
        broken.truncate(30);
        assert_eq!(store_avatar(dir.path(), &broken), Err(AvatarError::Unsupported));
    }

    #[test]
    fn oversized_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(store_avatar(dir.path(), &vec![0u8; MAX_BYTES + 1]), Err(AvatarError::TooLarge));
    }

    #[test]
    fn file_name_validation() {
        assert!(is_valid_file_name("0123456789abcdef.png"));
        for bad in ["../botroom.db", "panel.secret", "0123456789ABCDEF.png", "0123456789abcde.png", "0123456789abcdef.jpg", "..\\x.png"] {
            assert!(!is_valid_file_name(bad), "{bad}");
        }
    }
}
