module app;

import std.ui as ui;

// All drawing is local until present. Keyboard and pointer input only request
// another frame when the color changes. Idle windows need no timer.
public flow main(args: Array<string>) -> i32 {
    return ui.run((app: ui.App) => {
        let window = app.open_window(ui.WindowOptions {
            title= "Etas Canvas", width= 320.0, height= 200.0,
            min= None, max= None, fullscreen= false,
        });
        var selected = false;
        window.request_frame();
        while true {
            match app.next_event() {
                Some(event) => {
                    match event.kind {
                        ui.Event::Frame(info) => {
                            var frame = ui.Frame::new(info.size);
                            frame.clear(ui.Color::white());
                            let color = if selected {
                                ui.Color { r= 235, g= 96, b= 52, a= 255 }
                            } else {
                                ui.Color::blue()
                            };
                            frame.fill_rect(ui.Rect::new(32.0, 32.0, 128.0, 96.0), ui.Paint::solid(color));
                            window.present(frame);
                        },
                        ui.Event::Key(key) => {
                            match key.kind {
                                ui.KeyKind::Press => {
                                    if key.logical == "Escape" {
                                        window.close();
                                        return 0;
                                    }
                                    selected = !selected;
                                    window.request_frame();
                                },
                                _ => {},
                            };
                        },
                        ui.Event::Pointer(pointer) => {
                            match pointer.phase {
                                ui.PointerPhase::Down => {
                                    selected = !selected;
                                    window.request_frame();
                                },
                                _ => {},
                            };
                        },
                        ui.Event::CloseRequested => { window.close(); return 0; },
                        ui.Event::Destroyed => { return 0; },
                        _ => {},
                    };
                },
                None => {},
            };
        }
        return 0;
    });
}
