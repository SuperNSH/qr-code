#![allow(dead_code)]

pub mod codes;

use nsh_qr_code::{Frame, GenerateOptions, QrMatrix, generate};

const QUIET_ZONE: usize = 4;

pub fn frame_of(matrix: &QrMatrix, scale: usize) -> Frame {
    let modules = matrix.size;
    let side = (modules + 2 * QUIET_ZONE) * scale;
    let mut luma = vec![255u8; side * side];
    draw(matrix, QUIET_ZONE, scale, side, &mut luma);
    Frame::new(side, side, luma).expect("the frame matches its own size")
}

pub fn qr_frame(data: &[u8], options: &GenerateOptions, scale: usize) -> Frame {
    let matrix = generate(data, options).expect("the test payload fits");
    frame_of(&matrix, scale)
}

pub fn two_code_frame(first: &QrMatrix, second: &QrMatrix, scale: usize) -> Frame {
    let cells = first.size.max(second.size);
    let gap = QUIET_ZONE;
    let side = (QUIET_ZONE + cells + gap + cells + QUIET_ZONE) * scale;
    let mut luma = vec![255u8; side * side];
    draw(first, QUIET_ZONE, scale, side, &mut luma);
    draw(second, QUIET_ZONE + cells + gap, scale, side, &mut luma);
    Frame::new(side, side, luma).expect("the frame matches its own size")
}

pub fn drawn(rows: &[&str]) -> Frame {
    let matrix = rows
        .iter()
        .flat_map(|row| row.bytes().map(|cell| cell == b'#'))
        .collect::<Vec<bool>>();
    let size = rows.len();
    let side = (size + 2 * QUIET_ZONE) * 4;
    let mut luma = vec![255u8; side * side];
    for y in 0..side {
        for x in 0..side {
            let (column, row) = (x / 4, y / 4);
            let inside = (QUIET_ZONE..QUIET_ZONE + size).contains(&column)
                && (QUIET_ZONE..QUIET_ZONE + size).contains(&row);
            if inside && matrix[(row - QUIET_ZONE) * size + column - QUIET_ZONE] {
                luma[y * side + x] = 0;
            }
        }
    }
    Frame::new(side, side, luma).expect("the frame matches its own size")
}

pub fn inverted(mut frame: Frame) -> Frame {
    for shade in &mut frame.luma {
        *shade = 255 - *shade;
    }
    frame
}

fn draw(matrix: &QrMatrix, offset_x: usize, scale: usize, side: usize, luma: &mut [u8]) {
    for y in 0..matrix.size {
        for x in 0..matrix.size {
            if !matrix.modules[y * matrix.size + x] {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    let column = (offset_x + x) * scale + dx;
                    let row = (QUIET_ZONE + y) * scale + dy;
                    luma[row * side + column] = 0;
                }
            }
        }
    }
}
