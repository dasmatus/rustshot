use crate::error::{Error, Result};
use std::collections::BTreeMap;

/// Typed `--set key=value` overrides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Params {
    values: BTreeMap<String, ParamValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Bool(bool),
    I64(i64),
    F64(f64),
    Text(String),
}

impl Params {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: ParamValue) {
        self.values.insert(key.into(), value);
    }

    pub fn parse_assignment(assignment: &str) -> Result<(String, ParamValue)> {
        let (key, raw) = assignment
            .split_once('=')
            .ok_or_else(|| Error::params(format!("expected key=value, got `{assignment}`")))?;
        if key.is_empty() {
            return Err(Error::params("parameter key must not be empty"));
        }
        Ok((key.to_string(), ParamValue::parse(raw)))
    }

    pub fn apply_set_flag(&mut self, assignment: &str) -> Result<()> {
        let (key, value) = Self::parse_assignment(assignment)?;
        self.set(key, value);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&ParamValue> {
        self.values.get(key)
    }

    pub fn f32_or(&self, key: &str, default: f32) -> Result<f32> {
        match self.values.get(key) {
            None => Ok(default),
            Some(ParamValue::F64(v)) => Ok(*v as f32),
            Some(ParamValue::I64(v)) => Ok(*v as f32),
            Some(other) => Err(Error::params(format!(
                "`{key}` must be a number, got {other:?}"
            ))),
        }
    }

    pub fn f64_or(&self, key: &str, default: f64) -> Result<f64> {
        match self.values.get(key) {
            None => Ok(default),
            Some(ParamValue::F64(v)) => Ok(*v),
            Some(ParamValue::I64(v)) => Ok(*v as f64),
            Some(other) => Err(Error::params(format!(
                "`{key}` must be a number, got {other:?}"
            ))),
        }
    }

    pub fn bool_or(&self, key: &str, default: bool) -> Result<bool> {
        match self.values.get(key) {
            None => Ok(default),
            Some(ParamValue::Bool(v)) => Ok(*v),
            Some(other) => Err(Error::params(format!(
                "`{key}` must be a bool, got {other:?}"
            ))),
        }
    }

    pub fn text_or<'a>(&'a self, key: &str, default: &'a str) -> Result<&'a str> {
        match self.values.get(key) {
            None => Ok(default),
            Some(ParamValue::Text(v)) => Ok(v.as_str()),
            Some(other) => Err(Error::params(format!(
                "`{key}` must be text, got {other:?}"
            ))),
        }
    }
}

impl ParamValue {
    pub fn parse(raw: &str) -> Self {
        if raw.eq_ignore_ascii_case("true") {
            return Self::Bool(true);
        }
        if raw.eq_ignore_ascii_case("false") {
            return Self::Bool(false);
        }
        if let Ok(v) = raw.parse::<i64>() {
            return Self::I64(v);
        }
        if let Ok(v) = raw.parse::<f64>() {
            return Self::F64(v);
        }
        Self::Text(raw.to_string())
    }
}
