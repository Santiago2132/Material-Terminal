//! `vte::Perform` implementation for `TerminalEngine`'s internal `EngineState`.

use super::block::OutputLine;
use super::engine::{EngineEvent, EngineState};
use super::osc::{parse_osc_notification, parse_osc8_uri};
use super::style::apply_sgr_params;
use vte::{Params, Perform};

impl Perform for EngineState {
    #[inline]
    fn print(&mut self, c: char) {
        if self.alt_screen_active {
            self.alt_grid.print_char(c);
            return;
        }
        self.primary_grid.print_char(c);
        if self.should_capture_block_output() {
            let style = self.style;
            if let Some(block) = self.active_block_mut() {
                block.push_char(c, style);
            }
        }
    }

    #[inline]
    fn execute(&mut self, byte: u8) {
        if byte == 0x07 {
            self.bell_count = self.bell_count.wrapping_add(1);
            self.pending_events.push(EngineEvent::Bell);
            return;
        }
        if self.alt_screen_active {
            self.alt_grid.execute(byte);
            return;
        }
        self.primary_grid.execute(byte);
        if !self.should_capture_block_output() {
            return;
        }
        let style = self.style;
        if let Some(block) = self.active_block_mut() {
            match byte {
                b'\n' | 0x0b | 0x0c => block.newline(),
                b'\r' => block.current_line_mut().carriage_return(),
                0x08 => block.current_line_mut().backspace(),
                b'\t' => block.current_line_mut().tab(style),
                _ => {}
            }
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        if params.is_empty() {
            return;
        }
        match params[0] {
            b"0" | b"2" if params.len() >= 2 => self.handle_osc_title(params[1]),
            b"7" if params.len() >= 2 => self.handle_osc7(params[1]),
            b"8" => self.current_hyperlink = parse_osc8_uri(params),
            b"9" | b"777" => {
                if let Some(msg) = parse_osc_notification(params) {
                    self.pending_events.push(EngineEvent::Notification(msg));
                }
            }
            b"133" => self.handle_osc133(params),
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        if intermediates == *b"?" && (action == 'h' || action == 'l') {
            let entering = action == 'h';
            let mut toggled_alt = false;
            for sub in params.iter() {
                if matches!(sub.first().copied(), Some(1049 | 1047 | 47)) {
                    toggled_alt = true;
                    if entering && !self.alt_screen_active {
                        self.alt_screen_active = true;
                        self.alt_grid
                            .reset(self.alt_grid.cols(), self.alt_grid.rows());
                        self.pending_events.push(EngineEvent::AltScreenEntered);
                    } else if !entering && self.alt_screen_active {
                        self.alt_screen_active = false;
                        self.pending_events.push(EngineEvent::AltScreenExited);
                    }
                }
            }
            if toggled_alt {
                return;
            }
        }

        if self.alt_screen_active {
            self.alt_grid.csi_dispatch(params, intermediates, action);
            return;
        }

        self.primary_grid
            .csi_dispatch(params, intermediates, action);

        if !intermediates.is_empty() || !self.should_capture_block_output() {
            return;
        }

        match action {
            'm' => apply_sgr_params(&mut self.style, params),
            'K' => {
                let mode = params
                    .iter()
                    .next()
                    .and_then(|s| s.first().copied())
                    .unwrap_or(0);
                if let Some(block) = self.active_block_mut() {
                    block.current_line_mut().erase_in_line(mode);
                    block.content_generation = block.content_generation.wrapping_add(1);
                }
            }
            'G' => {
                let col = params
                    .iter()
                    .next()
                    .and_then(|s| s.first().copied())
                    .unwrap_or(1)
                    .saturating_sub(1) as usize;
                if let Some(block) = self.active_block_mut() {
                    block.current_line_mut().set_col(col);
                }
            }
            'J' => {
                let mode = params
                    .iter()
                    .next()
                    .and_then(|s| s.first().copied())
                    .unwrap_or(0);
                if (mode == 2 || mode == 3)
                    && let Some(block) = self.active_block_mut()
                {
                    block.output_lines.clear();
                    block.output_lines.push_back(OutputLine::default());
                    block.active_line_idx = 0;
                    block.content_generation = block.content_generation.wrapping_add(1);
                }
            }
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        if self.alt_screen_active {
            self.alt_grid.esc_dispatch(intermediates, byte);
        } else {
            self.primary_grid.esc_dispatch(intermediates, byte);
        }
    }
}
