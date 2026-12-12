pub(crate) fn over_white([red, green, blue, alpha]: [u8; 4]) -> [u8; 3] {
    [red, green, blue].map(|channel| {
        let foreground = u16::from(channel) * u16::from(alpha);
        let background = u16::from(u8::MAX) * u16::from(u8::MAX - alpha);
        ((foreground + background) / u16::from(u8::MAX)) as u8
    })
}
