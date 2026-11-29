//! Faults tab (faults plan F2): wire faults on the ECU's analogue inputs, added and cleared
//! through the session's `fault_add` and `fault_clear` (the one validator), and what the ECU
//! has stored. A fault is the user's (a switch); what the ECU stores is the strategy's (an
//! indicator).

use crate::app::{BannerKind, EecApp};
use crate::machine::Origin;
use crate::theme::{self, table};
use eec_emu::faults::{Clear, FaultState, TargetMap, input_name, parse_spec};
use eec_emu::session::Command as SessionCommand;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

/// The columns: (header, width px, glossary key).
pub const COLUMNS: [(&str, f32, &str); 7] = [
    ("#", 30., "fault.#"),
    ("Target", 90., "fault.Target"),
    ("Pin", 60., "fault.Pin"),
    ("Fault", 100., "fault.Fault"),
    ("Reads", 70., "fault.Reads"),
    ("When", 150., "fault.When"),
    ("State", 70., "fault.State"),
];

/// The targets the ledger names, as the hint beside the field shows them.
pub fn target_hint(map: &TargetMap) -> String {
    let named: Vec<&str> = map.targets.iter().map(|t| t.name.as_str()).collect();
    let mut raw = format!("ad:0-{}", map.ad_channels.saturating_sub(1));
    if map.ext_channels > 0 {
        raw.push_str(&format!(", ext:0-{}", map.ext_channels - 1));
    }
    if named.is_empty() { format!("Targets: {raw}") } else { format!("Targets: {}; {raw}", named.join(", ")) }
}

impl EecApp {
    /// Adds the fault the field holds; a refusal shows the session's reason.
    pub(crate) fn submit_fault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.fault_input.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let r = parse_spec(&text).map_err(|e| e.to_string()).and_then(|spec| self.machine.fault_command(SessionCommand::FaultAdd { spec }, Origin::Ui));
        match r {
            Ok(()) => self.fault_input.update(cx, |i, cx| i.set_value("", window, cx)),
            Err(e) => self.toast(BannerKind::Error, e),
        }
        cx.notify();
    }

    fn clear_fault(&mut self, which: Clear, cx: &mut Context<Self>) {
        if let Err(e) = self.machine.fault_command(SessionCommand::FaultClear { which }, Origin::Ui) {
            self.toast(BannerKind::Error, e);
        }
        cx.notify();
    }

    // Gate: CONSUMERS[faults] "ui Faults tab".
    pub(crate) fn render_faults(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme::tok();
        let muted = theme::muted();
        let (faults, now) = self.machine.faults();
        let sps = self.machine.states_per_second() as f64;
        let secs = |s: u64| theme::fixed(s as f64 / sps, 1);
        let hint = self.machine.fault_target_map().map(|m| target_hint(&m)).unwrap_or_default();
        let button = |id: &'static str, label: &'static str| Button::new(id).xsmall().label(label).tab_stop(false);

        let add = theme::button(button("fault-add", "Add").on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.submit_fault(window, cx))), false);
        let clear_all = theme::button(
            button("fault-clear-all", "Clear all").disabled(faults.is_empty()).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_fault(Clear::All, cx))),
            false,
        );
        let field = div()
            .id("fault-spec")
            .w(px(260.))
            .flex_none()
            .child(Input::new(&self.fault_input).xsmall().font_family(t.mono))
            .tooltip(theme::gloss("fault.spec"));
        let bar = h_flex()
            .gap_2()
            .child(field)
            .child(theme::tipped("fault-add-tip", add, theme::gloss("fault.Add")))
            .child(theme::tipped("fault-clear-all-tip", clear_all, theme::gloss("fault.Clear all")))
            .child(div().id("fault-targets").text_size(px(t.t_note)).text_color(muted).whitespace_nowrap().overflow_hidden().child(hint).tooltip(theme::gloss("fault.Targets")));

        let header = table::row()
            .children(COLUMNS.iter().map(|(h, w, key)| div().id(*key).child(table::header_cell(*h, *w, false)).tooltip(theme::gloss(key))))
            .child(table::header_cell("", 60., false));
        let rows: Vec<AnyElement> = faults
            .iter()
            .map(|f| {
                let state = f.state(now);
                let when = match f.until {
                    Some(u) => format!("{} to {} s", secs(f.from), secs(u)),
                    None => format!("from {} s", secs(f.from)),
                };
                let id = f.id;
                let clear = theme::button(
                    Button::new(SharedString::from(format!("fault-clear-{id}"))).xsmall().label("Clear").tab_stop(false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.clear_fault(Clear::Id(id), cx))),
                    false,
                );
                // A row tall enough for its state chip and Clear button.
                table::row()
                    .h(px(t.row + 8.))
                    .font_family(t.mono)
                    .child(table::num_cell(id.to_string(), COLUMNS[0].1))
                    .child(table::label_cell(f.target.clone(), COLUMNS[1].1))
                    .child(table::label_cell(input_name(f.input), COLUMNS[2].1))
                    .child(table::label_cell(f.kind.name(), COLUMNS[3].1))
                    .child(table::num_cell(f.counts.to_string(), COLUMNS[4].1))
                    .child(table::label_cell(when, COLUMNS[5].1))
                    .child(div().w(px(COLUMNS[6].1)).flex_none().px_1().child(theme::chip(state.name(), state == FaultState::Active)))
                    .child(div().w(px(60.)).flex_none().child(clear))
                    .into_any_element()
            })
            .collect();
        let list = if rows.is_empty() {
            v_flex().child(div().py_2().text_color(muted).child("No faults. Type one above, such as ect open, and press Add."))
        } else {
            v_flex().children(rows)
        };

        // What the ECU has stored (the strategy's indicator, read from its RAM).
        let stored = match self.machine.stored_codes() {
            Some(codes) if codes.is_empty() => Some("none".to_string()),
            Some(codes) => Some(codes.into_iter().map(|c| c.code).collect::<Vec<_>>().join(" ")),
            None => None,
        };
        let stored_row = stored.map(|s| theme::kv_tip("fault-stored", "Stored codes", s, crate::glossary::text("fault.Stored codes")));

        v_flex()
            .id("faults-tab")
            .flex_1()
            .min_h_0()
            .w_full()
            .gap_1()
            .px_2()
            .py_1()
            .overflow_y_scroll()
            .child(bar)
            .child(header)
            .child(list)
            .children(stored_row)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::target_hint;
    use eec_emu::faults::TargetMap;
    use eec_emu::ledger::{AnalogIn, Pin};

    #[test]
    fn the_hint_names_the_ledgers_targets_then_the_raw_inputs() {
        let t = eec_emu::faults::Target { name: "ect".into(), aliases: vec![], pin: Pin::Ad(8), input: AnalogIn::Ad(8), wiring: None };
        let m = TargetMap { targets: vec![t], ad_channels: 16, ext_channels: 32, others: vec![] };
        assert_eq!(target_hint(&m), "Targets: ect; ad:0-15, ext:0-31");
        assert_eq!(target_hint(&TargetMap { ad_channels: 13, ..Default::default() }), "Targets: ad:0-12");
    }
}
