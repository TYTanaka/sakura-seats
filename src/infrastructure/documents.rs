use std::{fmt::Write, io::Cursor};

use image::{ImageReader, Limits};
use qrcode::{Color, QrCode, render::svg};

pub const QR_PREFIX: &str = "BEANSTALK:";

pub fn qr_svg(token: &str) -> Result<String, qrcode::types::QrError> {
    let qr = QrCode::new(format!("{QR_PREFIX}{token}").as_bytes())?;
    Ok(qr.render::<svg::Color>().min_dimensions(224, 224).build())
}

pub fn scan_photo(bytes: &[u8]) -> Option<String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_luma8();
    let mut image = rqrr::PreparedImage::prepare(image);
    image
        .detect_grids()
        .into_iter()
        .filter_map(|grid| grid.decode().ok().map(|(_, value)| value))
        .find(|value| value.starts_with(QR_PREFIX))
}

pub fn ticket_pdf(
    order_number: &str,
    tickets: &[(String, String)],
) -> Result<Vec<u8>, qrcode::types::QrError> {
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::new(),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ];
    let mut pages = Vec::with_capacity(tickets.len());
    for (seat, token) in tickets {
        let page = objects.len() + 1;
        pages.push(format!("{page} 0 R"));
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 420 520] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", page + 1
        ));
        let qr = QrCode::new(format!("{QR_PREFIX}{token}").as_bytes())?;
        let edge = qr.width();
        let mut operations = format!(
            "BT /F1 24 Tf 44 467 Td (Jack and the Beanstalk!?) Tj ET\n\
             BT /F1 12 Tf 44 435 Td (May 4, 2027 - 15:00, Sakura Plaza Hall) Tj ET\n\
             BT /F1 12 Tf 44 412 Td ({order_number}) Tj ET\n\
             BT /F1 20 Tf 44 368 Td ({seat}) Tj ET\n\
             BT /F1 12 Tf 44 62 Td (Present this code at the entrance. Single admission.) Tj ET\n"
        );
        for y in 0..edge {
            for x in 0..edge {
                if qr[(x, y)] == Color::Dark {
                    let _ = writeln!(
                        operations,
                        "{} {} 5 5 re",
                        110 + x * 5,
                        128 + (edge - 1 - y) * 5
                    );
                }
            }
        }
        operations.push_str("f\n");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{operations}endstream",
            operations.len()
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Count {} /Kids [{}] >>",
        pages.len(),
        pages.join(" ")
    );
    let mut body = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(body.len());
        let _ = writeln!(body, "{} 0 obj\n{object}\nendobj", index + 1);
    }
    let start = body.len();
    let _ = writeln!(body, "xref\n0 {}\n0000000000 65535 f ", offsets.len() + 1);
    for offset in offsets {
        let _ = writeln!(body, "{offset:010} 00000 n ");
    }
    let _ = writeln!(
        body,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF",
        objects.len() + 1
    );
    Ok(body.into_bytes())
}
