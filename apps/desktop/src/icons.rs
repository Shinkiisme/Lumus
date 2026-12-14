use iced::{
    Color,
    widget::{Svg, svg},
};
pub fn icon(name: &str, size: u32, color: Color) -> Svg<'static> {
    let path = match name {
        "gear" => {
            "M10 2h4l.6 2.6 2 .9 2.3-1.3 2 3.5-2 1.8.2 2.2 2.5 1-.8 4-2.7-.1-1.5 1.7.7 2.6-3.8 1.3L12 20l-1.5 2.2-3.8-1.3.7-2.6-1.5-1.7-2.7.1-.8-4 2.5-1 .2-2.2-2-1.8 2-3.5 2.3 1.3 2-.9ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0"
        }
        "bell" => "M6 9a6 6 0 0 1 12 0c0 6 3 8 3 8H3s3-2 3-8M10 21h4",
        "refresh" => "M3 11a9 9 0 0 1 15-5l3 3m0-6v6h-6M21 13a9 9 0 0 1-15 5l-3-3m0 6v-6h6",
        "search" => "M17 17l5 5 M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0",
        "sun" => {
            "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 1v2m0 18v2M1 12h2m18 0h2M4 4l1.5 1.5m13 13L20 20M4 20l1.5-1.5m13-13L20 4"
        }
        "moon" => "M21 14A9.5 9.5 0 0 1 10 3a9.5 9.5 0 1 0 11 11Z",
        "done" => "M21 12a9 9 0 1 1-9-9q3 0 5 1M8 11l4 4 10-10",
        "tick" => "M5 12.5 10 17.5 19 7",
        "left" => "m14 6-6 6 6 6",
        "right" => "m10 6 6 6-6 6",
        "code" => "m7 7-5 5 5 5m10-10 5 5-5 5M14 4l-4 16",
        "db" => "M4 6a8 3 0 1 0 16 0 8 3 0 1 0-16 0v12a8 3 0 0 0 16 0V6M4 12a8 3 0 0 0 16 0",
        "net" => "M9 3h6v5H9zM2 16h6v5H2zM16 16h6v5h-6zM12 8v4m-7 4v-4h14v4",
        "chart" => "M3 3v18h18M7 16l4-6 4 2 6-7",
        "cpu" => "M5 5h14v14H5zM9 9h6v6H9zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3M19 9h3m-3 6h3",
        "draft" => "M14 5l5 5M4 20l5-1L21 7a2 2 0 0 0 0-3l-1-1a2 2 0 0 0-3 0L5 15Z",
        "clock" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
        "check" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6m0 3v.1",
        "close" => "M6 6l12 12M18 6 6 18",
        _ => unreachable!(),
    };
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"#
    );
    svg(svg::Handle::from_memory(xml.into_bytes()))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}
