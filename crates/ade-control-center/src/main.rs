//! ADE Control Center — native GUI for the ADE Bootstrapper, drawn with Rune.
//! Presentation layer only: all domain logic lives in ade-core, in-process.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod app;
mod capability_page;
mod console;
mod data;
mod gallery;
mod group_page;
mod header;
mod icons;
mod inspector;
mod modals;
mod nav;
mod overview;
mod projects;
mod provider_list;
mod sidebar;
#[cfg(test)]
mod snapshots;
#[cfg(test)]
mod stress;
#[cfg(test)]
mod testkit;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

fn main() {
    app::application().run();
}
