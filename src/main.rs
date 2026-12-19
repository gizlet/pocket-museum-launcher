use raylib_sys as rl;
fn main() {
    let size = if cfg!(feature = "gizlet-os") {
        (0, 0)
    } else {
        (1024, 768)
    };
    unsafe {
        rl::InitWindow(size.0, size.1, c"Pocket Museum".as_ptr());
        if !rl::IsWindowReady() {
            return;
        }
        rl::BeginDrawing();
        rl::ClearBackground(rl::Color {
            r: 18,
            g: 18,
            b: 20,
            a: 255,
        });
        let title = c"Pocket Museum".as_ptr();
        let h = rl::GetScreenHeight();
        let px = h / 16;
        rl::DrawText(
            title,
            (rl::GetScreenWidth() - rl::MeasureText(title, px)) / 2,
            (h - px) / 2,
            px,
            rl::Color {
                r: 241,
                g: 208,
                b: 144,
                a: 255,
            },
        );
        rl::EndDrawing();
        rl::CloseWindow();
    }
}
