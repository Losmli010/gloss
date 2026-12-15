//! 修复件：语义修复里不碰模型的三样——引导表、请求构造与验收判据。三样各
//! 是只读查找或纯函数：只依赖闭环层的类型与引导数据，不写日志、不读时钟、
//! 不取随机数、不做输入输出、不含浮点；依赖方向单向，闭环层不反向依赖修复
//! 件。宿主各归各的另三样——对话上下文、凭据与落地方式——留在生产侧的修
//! 复轮与开发侧的命令行，本层不碰模型；判定全总且确定，同输入两次调用逐位
//! 相同。

pub mod accept;
pub mod guide;
pub mod request;

pub use accept::{Acceptance, Assessment, NamedDiagnostic, Outcome, accept};
pub use guide::GuideTable;
pub use request::{RepairRequest, RepairRow, RequestItem, build_request, named_positions};
