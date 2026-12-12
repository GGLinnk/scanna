use windows::{
    Win32::{
        Foundation::ERROR_INSUFFICIENT_BUFFER,
        Graphics::Printing::{
            EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL,
            PRINTER_INFO_2W,
        },
    },
    core::{PCWSTR, PWSTR},
};

use crate::printer::{PrintQueue, Printer, PrinterError};

use super::{buffer::SpoolBuffer, system_error};

pub(super) const PRINTER_DETAILS_LEVEL: u32 = 2;
const DIRECT_PORT_PREFIXES: &[&str] = &[
    "USB", "DOT4", "WSD", "IP_", "LPT", "COM", "BTH", "IPP", "TCP", "HTTP", "\\\\",
];

pub(in crate::printer) fn discover() -> Result<Vec<PrintQueue>, PrinterError> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let mut needed = 0;
    let mut count = 0;
    // The initial call queries the byte count without allocating a printer buffer.
    let probe = unsafe {
        EnumPrintersW(
            flags,
            PCWSTR::null(),
            PRINTER_DETAILS_LEVEL,
            None,
            &mut needed,
            &mut count,
        )
    };
    if let Err(error) = probe
        && error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
    {
        return Err(system_error("list printers")(error));
    }
    if needed == 0 {
        return Ok(Vec::new());
    }
    let mut buffer = SpoolBuffer::allocate(needed as usize);
    unsafe {
        EnumPrintersW(
            flags,
            PCWSTR::null(),
            PRINTER_DETAILS_LEVEL,
            Some(buffer.bytes()),
            &mut needed,
            &mut count,
        )
    }
    .map_err(system_error("read the printer list"))?;
    // A successful Level 2 query initializes count entries and the strings they point to.
    let entries =
        unsafe { std::slice::from_raw_parts(buffer.ptr::<PRINTER_INFO_2W>(), count as usize) };
    let default = default_printer();
    let mut printers = Vec::new();
    for entry in entries {
        let name = text(entry.pPrinterName);
        if !name.is_empty() && supports_direct_print(entry) {
            printers.push(PrintQueue {
                printer: Printer {
                    is_default: default.as_ref() == Some(&name),
                    name,
                },
                state: super::state::condition(entry.Status, entry.Attributes),
                jobs: Some(entry.cJobs),
            });
        }
    }
    printers.sort_by(|left, right| {
        right
            .printer
            .is_default
            .cmp(&left.printer.is_default)
            .then_with(|| left.printer.name.cmp(&right.printer.name))
    });
    Ok(printers)
}

pub(super) fn supports_direct_print(entry: &PRINTER_INFO_2W) -> bool {
    direct_ports(&text(entry.pPortName))
}

fn direct_ports(ports: &str) -> bool {
    !ports.is_empty()
        && ports.split(',').all(|port| {
            let port = port.trim().to_ascii_uppercase();
            DIRECT_PORT_PREFIXES
                .iter()
                .any(|prefix| port.starts_with(prefix))
                || port.parse::<std::net::IpAddr>().is_ok()
        })
}

fn text(value: PWSTR) -> String {
    if value.is_null() {
        String::new()
    } else {
        // These strings are owned by the active spooler buffer.
        unsafe { value.to_string() }.unwrap_or_default()
    }
}

fn default_printer() -> Option<String> {
    let mut length = 0;
    let _ = unsafe { GetDefaultPrinterW(None, &mut length) };
    if length == 0 {
        return None;
    }
    let mut data = vec![0; length as usize];
    unsafe { GetDefaultPrinterW(Some(PWSTR(data.as_mut_ptr())), &mut length) }
        .ok()
        .ok()?;
    String::from_utf16(data.get(..length.checked_sub(1)? as usize)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_prompt_and_file_ports_never_enter_direct_print() {
        assert!(direct_ports("USB001"));
        assert!(direct_ports("WSD-e8f8,IP_192.0.2.1"));
        assert!(!direct_ports("PORTPROMPT:"));
        assert!(!direct_ports("FILE:"));
        assert!(!direct_ports("SHRFAX:"));
        assert!(!direct_ports("USB001,PORTPROMPT:"));
        assert!(!direct_ports(""));
    }
}
