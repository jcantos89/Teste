//! CRM e gestão financeira local para pizzaria e esfiharia.
//!
//! Dependências entre camadas: `ui` → `application` → `infrastructure` → `domain`.

pub mod application;
pub mod config;
pub mod domain;
pub mod erro;
pub mod infrastructure;
pub mod ui;
