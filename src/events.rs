use crate::models::*;
use crate::remote_ops::{DockerContainer, DockerResource, GitSnapshot, ServiceInfo, TimerInfo};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoticeKind {
    Info,
    Success,
    Error,
}

#[derive(Debug)]
pub enum AppEvent {
    SessionConnected {
        session_id: u64,
        latency_ms: u128,
        host_key: Option<HostKeyObservation>,
    },
    SessionData {
        session_id: u64,
        data: Vec<u8>,
    },
    SessionError {
        session_id: u64,
        message: String,
    },
    SessionClosed {
        session_id: u64,
        exit_code: Option<u32>,
    },
    SftpReady {
        session_id: u64,
        ok: bool,
        error: Option<String>,
    },
    SftpListing {
        session_id: u64,
        path: String,
        entries: Vec<RemoteEntry>,
        error: Option<String>,
    },
    SftpOpDone {
        session_id: u64,
        message: Option<String>,
        error: Option<String>,
    },
    TransferUpdate(TransferItem),
    MonitorData {
        session_id: u64,
        stats: MonitorStats,
    },
    MonitorError {
        session_id: u64,
        error: String,
    },
    ProcessData {
        session_id: u64,
        processes: Vec<ProcessInfo>,
    },
    ServicesData {
        session_id: u64,
        services: Vec<ServiceInfo>,
        error: Option<String>,
    },
    DockerData {
        session_id: u64,
        containers: Vec<DockerContainer>,
        error: Option<String>,
    },
    LogData {
        request_id: u64,
        content: Option<String>,
        error: Option<String>,
    },
    RemoteActionDone {
        session_id: u64,
        context: String,
        message: Option<String>,
        error: Option<String>,
    },
    RemoteDirListing {
        request_id: u64,
        session_id: u64,
        path: String,
        entries: Vec<RemoteEntry>,
        error: Option<String>,
    },
    RemoteFileLoaded {
        request_id: u64,
        session_id: u64,
        path: String,
        content: Option<String>,
        error: Option<String>,
    },
    RemoteFileSaved {
        request_id: u64,
        session_id: u64,
        path: String,
        created: bool,
        error: Option<String>,
    },
    SftpSearchDone {
        request_id: u64,
        session_id: u64,
        root: String,
        query: String,
        results: Vec<RemoteEntry>,
        truncated: bool,
        error: Option<String>,
    },
    TunnelState {
        tunnel_id: String,
        state: TunnelState,
        error: Option<String>,
    },
    TunnelStats {
        tunnel_id: String,
        active_conns: u32,
        total_conns: u64,
        bytes_up: u64,
        bytes_down: u64,
    },
    HostCheckDone {
        host_id: String,
        result: Result<u64, String>,
    },
    Notice {
        message: String,
        kind: NoticeKind,
    },
    SftpPreview {
        request_id: u64,
        session_id: u64,
        path: String,
        name: String,
        data: Option<Vec<u8>>,
        error: Option<String>,
    },
    TimersData {
        session_id: u64,
        timers: Vec<TimerInfo>,
        error: Option<String>,
    },
    DockerResourcesData {
        session_id: u64,
        images: Vec<DockerResource>,
        volumes: Vec<DockerResource>,
        networks: Vec<DockerResource>,
        error: Option<String>,
    },
    GitData {
        session_id: u64,
        data: Result<GitSnapshot, String>,
    },
    GitDiffData {
        request_id: u64,
        session_id: u64,
        path: String,
        content: Option<String>,
        error: Option<String>,
    },
}