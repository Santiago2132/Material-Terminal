//! Compact binary codec (`MTSN\x01`) + pure-Rust DEFLATE compression for `EngineSnapshotData`,
//! plus smart tail-preserving trimming when a single pane exceeds available storage budget.

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use mt_core::PaneMode;
use mt_vt::{BlockSnapshotData, CellFlags, EngineSnapshotData, StyledSpan, TermColor, TextStyle};
use std::io::{self, Read, Write};
use std::path::PathBuf;

const MAGIC: &[u8; 5] = b"MTSN\x01";

/// Compresses and writes `data` into `out` (which can be a `BudgetedWriter`).
pub fn encode_snapshot<W: Write>(data: &EngineSnapshotData, mut out: W) -> io::Result<()> {
    out.write_all(MAGIC)?;
    let mut enc = DeflateEncoder::new(out, Compression::fast());
    write_u32(&mut enc, data.cols as u32)?;
    write_u32(&mut enc, data.rows as u32)?;
    write_u8(
        &mut enc,
        match data.mode {
            PaneMode::Blocks => 0,
            PaneMode::Stream => 1,
        },
    )?;
    write_str(&mut enc, &data.current_dir.to_string_lossy())?;
    write_opt_str(&mut enc, data.current_git_branch.as_deref())?;
    write_opt_str(&mut enc, data.title.as_deref())?;

    write_u32(&mut enc, data.blocks.len() as u32)?;
    for blk in &data.blocks {
        write_str(&mut enc, &blk.command_text)?;
        write_str(&mut enc, &blk.working_dir.to_string_lossy())?;
        write_opt_str(&mut enc, blk.git_branch.as_deref())?;
        match blk.exit_code {
            Some(c) => {
                write_u8(&mut enc, 1)?;
                enc.write_all(&c.to_le_bytes())?;
            }
            None => write_u8(&mut enc, 0)?,
        }
        let flags = (u8::from(blk.interrupted)) | (u8::from(blk.is_collapsed) << 1);
        write_u8(&mut enc, flags)?;
        enc.write_all(&blk.duration_ms.to_le_bytes())?;
        write_u32(&mut enc, blk.lines.len() as u32)?;
        for line in &blk.lines {
            write_spans(&mut enc, line)?;
        }
    }

    write_rows(&mut enc, &data.scrollback)?;
    write_rows(&mut enc, &data.screen)?;
    write_u32(&mut enc, data.cursor_row as u32)?;
    write_u32(&mut enc, data.cursor_col as u32)?;

    let mut inner = enc.finish()?;
    inner.flush()?;
    Ok(())
}

/// Decompresses and decodes an `EngineSnapshotData` from `input`.
pub fn decode_snapshot<R: Read>(mut input: R) -> io::Result<EngineSnapshotData> {
    let mut magic = [0u8; 5];
    input.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid Material Terminal snapshot header",
        ));
    }

    let mut dec = DeflateDecoder::new(input);
    let cols = read_u32(&mut dec)? as usize;
    let rows = read_u32(&mut dec)? as usize;
    let mode = match read_u8(&mut dec)? {
        1 => PaneMode::Stream,
        _ => PaneMode::Blocks,
    };
    let current_dir = PathBuf::from(read_str(&mut dec)?);
    let current_git_branch = read_opt_str(&mut dec)?;
    let title = read_opt_str(&mut dec)?;

    let block_count = read_u32(&mut dec)? as usize;
    let mut blocks = Vec::with_capacity(block_count.min(4096));
    for _ in 0..block_count {
        let command_text = read_str(&mut dec)?;
        let working_dir = PathBuf::from(read_str(&mut dec)?);
        let git_branch = read_opt_str(&mut dec)?;
        let exit_code = if read_u8(&mut dec)? != 0 {
            let mut b = [0u8; 4];
            dec.read_exact(&mut b)?;
            Some(i32::from_le_bytes(b))
        } else {
            None
        };
        let flags = read_u8(&mut dec)?;
        let interrupted = (flags & 1) != 0;
        let is_collapsed = (flags & 2) != 0;
        let mut dur = [0u8; 8];
        dec.read_exact(&mut dur)?;
        let duration_ms = u64::from_le_bytes(dur);

        let line_count = read_u32(&mut dec)? as usize;
        let mut lines = Vec::with_capacity(line_count.min(16_384));
        for _ in 0..line_count {
            lines.push(read_spans(&mut dec)?);
        }
        blocks.push(BlockSnapshotData {
            command_text,
            working_dir,
            git_branch,
            exit_code,
            interrupted,
            duration_ms,
            is_collapsed,
            lines,
        });
    }

    let scrollback = read_rows(&mut dec)?;
    let screen = read_rows(&mut dec)?;
    let cursor_row = read_u32(&mut dec)? as usize;
    let cursor_col = read_u32(&mut dec)? as usize;

    Ok(EngineSnapshotData {
        cols,
        rows,
        mode,
        current_dir,
        current_git_branch,
        title,
        blocks,
        scrollback,
        screen,
        cursor_row,
        cursor_col,
    })
}

/// Trims older blocks, lines per block, and oldest scrollback rows while preserving recent history.
pub fn trim_snapshot_data(data: &mut EngineSnapshotData, keep_ratio: f32) {
    let ratio = keep_ratio.clamp(0.05, 0.9);
    if data.blocks.len() > 2 {
        let keep = ((data.blocks.len() as f32 * ratio).ceil() as usize).max(1);
        let drop_n = data.blocks.len().saturating_sub(keep);
        data.blocks.drain(0..drop_n);
    }
    for blk in &mut data.blocks {
        if blk.lines.len() > 32 {
            let keep = ((blk.lines.len() as f32 * ratio).ceil() as usize).max(16);
            let drop_n = blk.lines.len().saturating_sub(keep);
            blk.lines.drain(0..drop_n);
        }
    }
    if data.scrollback.len() > 32 {
        let keep = ((data.scrollback.len() as f32 * ratio).ceil() as usize).max(16);
        let drop_n = data.scrollback.len().saturating_sub(keep);
        data.scrollback.drain(0..drop_n);
    }
}

fn write_rows<W: Write>(w: &mut W, rows: &[(bool, Vec<StyledSpan>)]) -> io::Result<()> {
    write_u32(w, rows.len() as u32)?;
    for (wrapped, spans) in rows {
        write_u8(w, u8::from(*wrapped))?;
        write_spans(w, spans)?;
    }
    Ok(())
}

fn read_rows<R: Read>(r: &mut R) -> io::Result<Vec<(bool, Vec<StyledSpan>)>> {
    let count = read_u32(r)? as usize;
    let mut rows = Vec::with_capacity(count.min(32_768));
    for _ in 0..count {
        let wrapped = read_u8(r)? != 0;
        let spans = read_spans(r)?;
        rows.push((wrapped, spans));
    }
    Ok(rows)
}

fn write_spans<W: Write>(w: &mut W, spans: &[StyledSpan]) -> io::Result<()> {
    write_u32(w, spans.len() as u32)?;
    for s in spans {
        write_color(w, s.style.fg)?;
        write_color(w, s.style.bg)?;
        write_u8(w, s.style.flags.bits())?;
        write_str(w, &s.text)?;
    }
    Ok(())
}

fn read_spans<R: Read>(r: &mut R) -> io::Result<Vec<StyledSpan>> {
    let count = read_u32(r)? as usize;
    let mut spans = Vec::with_capacity(count.min(2048));
    for _ in 0..count {
        let fg = read_color(r)?;
        let bg = read_color(r)?;
        let flags = CellFlags::from_bits(read_u8(r)?);
        let text = read_str(r)?;
        spans.push(StyledSpan {
            text,
            style: TextStyle { fg, bg, flags },
        });
    }
    Ok(spans)
}

fn write_color<W: Write>(w: &mut W, color: TermColor) -> io::Result<()> {
    match color {
        TermColor::Default => write_u8(w, 0),
        TermColor::Indexed(i) => {
            write_u8(w, 1)?;
            write_u8(w, i)
        }
        TermColor::Rgb(r, g, b) => w.write_all(&[2, r, g, b]),
    }
}

fn read_color<R: Read>(r: &mut R) -> io::Result<TermColor> {
    match read_u8(r)? {
        1 => Ok(TermColor::Indexed(read_u8(r)?)),
        2 => {
            let mut rgb = [0u8; 3];
            r.read_exact(&mut rgb)?;
            Ok(TermColor::Rgb(rgb[0], rgb[1], rgb[2]))
        }
        _ => Ok(TermColor::Default),
    }
}

fn write_u8<W: Write>(w: &mut W, v: u8) -> io::Result<()> {
    w.write_all(&[v])
}

fn read_u8<R: Read>(r: &mut R) -> io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn write_u32<W: Write>(w: &mut W, v: u32) -> io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn read_u32<R: Read>(r: &mut R) -> io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn write_str<W: Write>(w: &mut W, s: &str) -> io::Result<()> {
    write_u32(w, s.len() as u32)?;
    w.write_all(s.as_bytes())
}

fn read_str<R: Read>(r: &mut R) -> io::Result<String> {
    let len = read_u32(r)? as usize;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn write_opt_str<W: Write>(w: &mut W, opt: Option<&str>) -> io::Result<()> {
    match opt {
        Some(s) => {
            write_u8(w, 1)?;
            write_str(w, s)
        }
        None => write_u8(w, 0),
    }
}

fn read_opt_str<R: Read>(r: &mut R) -> io::Result<Option<String>> {
    if read_u8(r)? != 0 {
        Ok(Some(read_str(r)?))
    } else {
        Ok(None)
    }
}
