use std::sync::Arc;

use nsh_base::theme;
use nsh_core::element::desktop::window;
use nsh_core::prelude::*;
use nsh_qr_code::{
    FakeBackend, FakeFrameSource, Frame, GenerateOptions, QrMatrix, QrScanner, decode_frame,
    generate,
};

const PAYLOAD: &[u8] = b"https://nsh.dev";

#[native_module("rust-app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[component]
pub fn App() -> impl IntoElement {
    let backend = FakeBackend::new();
    let scanner = QrScanner::with_backend(backend.clone());
    window()
        .id("main")
        .content(move || screen(scanner.clone(), backend.clone()))
}

pub fn screen(scanner: QrScanner, backend: FakeBackend) -> impl IntoElement {
    let owner = Owner::current();
    let status = signal("ready".to_owned());
    let inflight = stored(None::<Spawned<()>>);
    let matrix = generate(PAYLOAD, &GenerateOptions::default()).expect("the example payload fits");
    let details = format!(
        "version {} · {} × {} modules · {:?} correction",
        matrix.version, matrix.size, matrix.size, matrix.ec_level
    );

    let on_scan = {
        let scanner = scanner.clone();
        let backend = backend.clone();
        move || {
            let scanner = scanner.clone();
            let backend = backend.clone();
            status.set("scanning".to_owned());
            let task = owner.run(|| {
                spawn(async move {
                    let matrix = generate(PAYLOAD, &GenerateOptions::default())
                        .expect("the example payload fits");
                    let frame = frame_of(&matrix, 4);
                    let found = decode_frame(&frame).expect("the drawn code decodes");
                    backend.set_frame_source(Some(Arc::new(FakeFrameSource::new(vec![frame]))));
                    match scanner.scan(&Default::default()).await {
                        Ok(code) => status.set(format!(
                            "decoded {} ({} code in the frame)",
                            code.text,
                            found.len()
                        )),
                        Err(error) => status.set(error.code().to_owned()),
                    }
                })
            });
            drop(inflight.replace(Some(task)));
        }
    };

    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_4()
        .p_6()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(text("nsh-qr-code"))
        .child(text("https://nsh.dev"))
        .child(text(details))
        .child(text(move || status.get()))
        .child(
            view()
                .test_id("scan")
                .role(AccessibilityRole::Button)
                .label("Scan the generated code")
                .on_press(on_scan)
                .child(text("Scan the generated code")),
        )
}

fn frame_of(matrix: &QrMatrix, scale: usize) -> Frame {
    let quiet = 4;
    let side = (matrix.size + quiet * 2) * scale;
    let mut luma = vec![255u8; side * side];
    for y in 0..matrix.size {
        for x in 0..matrix.size {
            if !matrix.modules[y * matrix.size + x] {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    let column = (quiet + x) * scale + dx;
                    let row = (quiet + y) * scale + dy;
                    luma[row * side + column] = 0;
                }
            }
        }
    }
    Frame::new(side, side, luma).expect("the frame matches its own size")
}
