//! Errors of statistics, distributions and scatter sampling.
use arrow::datatypes::DataType;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AnalysisError {
    #[error("histogram needs at least one finite value")]
    NoFiniteValues,
    #[error("column of type {data_type} has no representable histogram domain")]
    UnrepresentableDomain { data_type: DataType },
    #[error("{operation:?} result exceeds the representable range of {data_type}")]
    ValueOutOfRange {
        operation: AnalysisOperation,
        data_type: DataType,
    },
    #[error("{operation:?} bins must be between {min} and {max}; received {value}")]
    InvalidBinCount {
        operation: AnalysisOperation,
        value: u32,
        min: u32,
        max: u32,
    },
    #[error("scatter limit must be between {min} and {max}; received {value}")]
    InvalidScatterLimit { value: u32, min: u32, max: u32 },
    #[error("{operation:?} does not support {data_type}")]
    UnsupportedType {
        operation: AnalysisOperation,
        data_type: DataType,
    },
    #[error("{operation:?} does not support {scale:?} on this axis")]
    UnsupportedAxisScale {
        operation: AnalysisOperation,
        scale: crate::AxisScale,
    },
    #[error(transparent)]
    Bound(#[from] crate::BoundError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisOperation {
    Statistics,
    Distribution,
    Values,
    Lengths,
    Structure,
    Scatter,
    FilterDistribution,
}
