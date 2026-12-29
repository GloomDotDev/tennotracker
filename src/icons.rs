//! Small line icons, all drawn on the same 16-point grid with the same weight.

macro_rules! icon {
    ($name:ident, $size:literal, $body:literal) => {
        pub const $name: &str = concat!(
            "<svg width=\"", $size, "\" height=\"", $size, "\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" ",
            "stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">", $body, "</svg>"
        );
    };
}

icon!(LEFT, "20", "<path d=\"M10 3.5 5.5 8l4.5 4.5\"/>");
icon!(RIGHT, "20", "<path d=\"M6 3.5 10.5 8 6 12.5\"/>");
icon!(SUN, "18", "<circle cx=\"8\" cy=\"8\" r=\"3\"/><path d=\"M8 1.2v1.6M8 13.2v1.6M1.2 8h1.6M13.2 8h1.6M3.2 3.2l1.1 1.1M11.7 11.7l1.1 1.1M3.2 12.8l1.1-1.1M11.7 4.3l1.1-1.1\"/>");
icon!(MOON, "18", "<path d=\"M13.6 9.7A6 6 0 0 1 6.3 2.4a6 6 0 1 0 7.3 7.3z\"/>");
icon!(GEAR, "18", "<circle cx=\"8\" cy=\"8\" r=\"2.2\"/><path d=\"M6.8 1.5h2.4l.4 1.9 1.3.8 1.9-.6 1.2 2.1-1.5 1.3v1.9l1.5 1.3-1.2 2.1-1.9-.6-1.3.8-.4 1.9H6.8l-.4-1.9-1.3-.8-1.9.6L2 10.2l1.5-1.3V7L2 5.7l1.2-2.1 1.9.6 1.3-.8z\"/>");
icon!(DROP, "18", "<path d=\"M8 1.8s4.5 4.9 4.5 8.1a4.5 4.5 0 0 1-9 0C3.5 6.7 8 1.8 8 1.8z\"/>");
icon!(SPARK, "18", "<path d=\"M7 2.5 8.4 6.1 12 7.5 8.4 8.9 7 12.5 5.6 8.9 2 7.5l3.6-1.4zM12.5 10.5l.6 1.4 1.4.6-1.4.6-.6 1.4-.6-1.4-1.4-.6 1.4-.6z\"/>");
icon!(LIST, "18", "<path d=\"M6 4h8M6 8h8M6 12h8M2.2 4h.6M2.2 8h.6M2.2 12h.6\"/>");
icon!(SAVE, "18", "<path d=\"M3 2.5h8l2.5 2.5v8.5h-11v-11zM5 2.5v4h5v-4M5 13.5v-4h6v4\"/>");
icon!(PHONE, "18", "<rect x=\"4\" y=\"1.5\" width=\"8\" height=\"13\" rx=\"2\"/><path d=\"M7 12.3h2\"/>");
