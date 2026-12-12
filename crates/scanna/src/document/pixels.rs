pub(crate) fn over_white([red, green, blue, alpha]: [u8; 4]) -> [u8; 3] {
    [red, green, blue].map(|channel| {
        let foreground = u16::from(channel) * u16::from(alpha);
        let background = u16::from(u8::MAX) * u16::from(u8::MAX - alpha);
        ((foreground + background) / u16::from(u8::MAX)) as u8
    })
}

pub(super) fn over_white16(channel: u16, alpha: u16) -> u16 {
    let foreground = u32::from(channel) * u32::from(alpha);
    let background = u32::from(u16::MAX) * u32::from(u16::MAX - alpha);
    ((foreground + background) / u32::from(u16::MAX)) as u16
}
