//! Immutable native module/function identities shared by compiler, verifier and VM.
use super::{Builtin, Value};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeModule {
    Math,
    Statistics,
    Random,
    Time,
    Json,
    Pathlib,
    Io,
    Os,
    Csv,
    Datetime,
    Logging,
    Argparse,
    Re,
    Tkinter,
    AstraNum,
}

macro_rules! native_functions {
    ($( $variant:ident => ($module:ident, $name:literal) ),+ $(,)?) => {
        #[derive(serde::Serialize,serde::Deserialize,Clone, Copy, Debug, PartialEq, Eq)]
        pub enum NativeFunction { $($variant),+ }
        impl NativeFunction {
            pub fn module(self)->NativeModule{match self { $(Self::$variant => NativeModule::$module,)+ }}
pub fn name(self) -> &'static str {
                match self { $(Self::$variant => concat!(stringify!($module), ".", $name)),+ }
            }
        }
        impl NativeModule {
            pub fn attribute(self, name: &str) -> Option<Value> {
                let function = match (self, name) {
                    (Self::Math, "pi") => return Some(Value::Float(std::f64::consts::PI)),
                    (Self::Math, "e") => return Some(Value::Float(std::f64::consts::E)),
                    (Self::Math, "tau") => return Some(Value::Float(std::f64::consts::TAU)),
                    $((Self::$module, $name) => NativeFunction::$variant,)+
                    _ => return None,
                };
                Some(Value::Builtin(Builtin::Native(function)))
            }
        }
    }
}

native_functions! {
NumArray => (AstraNum, "array"),
NumZeros => (AstraNum, "zeros"),
NumShape => (AstraNum, "shape"),
NumDtype => (AstraNum, "dtype"),
NumNbytes => (AstraNum, "nbytes"),
NumTranspose => (AstraNum, "transpose"),
NumGet => (AstraNum, "get"),
NumTolist => (AstraNum, "tolist"),
NumSum => (AstraNum, "sum"),
NumDot => (AstraNum, "dot"),
NumMatmul => (AstraNum, "matmul"),
NumAdd => (AstraNum, "add"),
NumSubtract => (AstraNum, "subtract"),
NumMultiply => (AstraNum, "multiply"),
NumDivide => (AstraNum, "divide"),
PathlibJoin => (Pathlib, "join"),
PathlibName => (Pathlib, "name"),
PathlibExists => (Pathlib, "exists"),
IoReadText => (Io, "read_text"),
IoWriteText => (Io, "write_text"),
OsGetcwd => (Os, "getcwd"),
OsPlatform => (Os, "platform"),
CsvLoads => (Csv, "loads"),
CsvDumps => (Csv, "dumps"),
DatetimeNow => (Datetime, "now"),
DatetimeFromtimestamp => (Datetime, "fromtimestamp"),
LoggingInfo => (Logging, "info"),
LoggingWarning => (Logging, "warning"),
ArgparseGet => (Argparse, "get"),
ArgparseFlag => (Argparse, "flag"),
ReSearch => (Re, "search"),
ReFindall => (Re, "findall"),
TkinterButton => (Tkinter, "button"),
Sqrt => (Math, "sqrt"), Exp => (Math, "exp"), Log => (Math, "log"),
    Log2 => (Math, "log2"), Log10 => (Math, "log10"), Pow => (Math, "pow"),
    Sin => (Math, "sin"), Cos => (Math, "cos"), Tan => (Math, "tan"),
    Asin => (Math, "asin"), Acos => (Math, "acos"), Atan => (Math, "atan"),
    Atan2 => (Math, "atan2"), Sinh => (Math, "sinh"), Cosh => (Math, "cosh"), Tanh => (Math, "tanh"),
    Degrees => (Math, "degrees"), Radians => (Math, "radians"),
    Ceil => (Math, "ceil"), Floor => (Math, "floor"), Trunc => (Math, "trunc"),
    Fabs => (Math, "fabs"), Hypot => (Math, "hypot"),
    Factorial => (Math, "factorial"), Gcd => (Math, "gcd"), Lcm => (Math, "lcm"),
    Isqrt => (Math, "isqrt"), Isfinite => (Math, "isfinite"), Isclose => (Math, "isclose"),
    Fsum => (Math, "fsum"),
    Mean => (Statistics, "mean"), Fmean => (Statistics, "fmean"), Median => (Statistics, "median"),
    Variance => (Statistics, "variance"), Pvariance => (Statistics, "pvariance"),
    Stdev => (Statistics, "stdev"), Pstdev => (Statistics, "pstdev"),
    Seed => (Random, "seed"), Random => (Random, "random"), Randint => (Random, "randint"),
    Randrange => (Random, "randrange"), Uniform => (Random, "uniform"),
    Choice => (Random, "choice"), Shuffle => (Random, "shuffle"),
    JsonLoads => (Json, "loads"), JsonDumps => (Json, "dumps"),
    Time => (Time, "time"), Monotonic => (Time, "monotonic"), PerfCounter => (Time, "perf_counter"),
    Expm1 => (Math, "expm1"), Log1p => (Math, "log1p"), Copysign => (Math, "copysign"),
    Fmod => (Math, "fmod"), Prod => (Math, "prod"),
    MedianLow => (Statistics, "median_low"), MedianHigh => (Statistics, "median_high"),
}

impl NativeModule {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "pathlib" => Some(Self::Pathlib),
            "io" => Some(Self::Io),
            "os" => Some(Self::Os),
            "csv" => Some(Self::Csv),
            "datetime" => Some(Self::Datetime),
            "logging" => Some(Self::Logging),
            "argparse" => Some(Self::Argparse),
            "re" => Some(Self::Re),
            "tkinter" => Some(Self::Tkinter),
            "astranum" => Some(Self::AstraNum),
            "math" => Some(Self::Math),
            "statistics" => Some(Self::Statistics),
            "random" => Some(Self::Random),
            "time" => Some(Self::Time),
            "json" => Some(Self::Json),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Pathlib => "pathlib",
            Self::Io => "io",
            Self::Os => "os",
            Self::Csv => "csv",
            Self::Datetime => "datetime",
            Self::Logging => "logging",
            Self::Argparse => "argparse",
            Self::Re => "re",
            Self::Tkinter => "tkinter",
            Self::AstraNum => "astranum",
            Self::Math => "math",
            Self::Statistics => "statistics",
            Self::Random => "random",
            Self::Time => "time",
            Self::Json => "json",
        }
    }
}
