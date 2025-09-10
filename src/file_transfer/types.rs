use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;
use uuid::Uuid;
use crate::messaging::types::PeerId;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FileMetadata {
    pub name: String,
    pub size: u64,
    pub hash: [u8; 32], // SHA-256
    pub chunk_count: u32,
    pub chunk_size: u32,
}

impl FileMetadata {
    pub fn new(name: String, size: u64, hash: [u8; 32], chunk_size: u32) -> Self {
        let chunk_count = ((size + chunk_size as u64 - 1) / chunk_size as u64) as u32;
        Self {
            name,
            size,
            hash,
            chunk_count,
            chunk_size,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FileChunk {
    pub transfer_id: Uuid,
    pub chunk_index: u32,
    pub data: Vec<u8>,
    pub chunk_hash: [u8; 32],
}

impl FileChunk {
    pub fn new(transfer_id: Uuid, chunk_index: u32, data: Vec<u8>) -> Self {
        use ring::digest;
        let chunk_hash = {
            let digest = digest::digest(&digest::SHA256, &data);
            let mut hash = [0u8; 32];
            hash.copy_from_slice(digest.as_ref());
            hash
        };
        
        Self {
            transfer_id,
            chunk_index,
            data,
            chunk_hash,
        }
    }
    
    pub fn verify_integrity(&self) -> bool {
        use ring::digest;
        let computed_hash = digest::digest(&digest::SHA256, &self.data);
        computed_hash.as_ref() == &self.chunk_hash
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransferStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransferDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferState {
    pub transfer_id: Uuid,
    pub peer_id: PeerId,
    pub direction: TransferDirection,
    pub metadata: FileMetadata,
    pub status: TransferStatus,
    pub file_path: PathBuf,
    pub received_chunks: std::collections::HashSet<u32>,
    pub progress: f64,
    pub created_at: SystemTime,
    pub last_activity: SystemTime,
    pub error_message: Option<String>,
}

impl TransferState {
    pub fn new_upload(
        peer_id: PeerId,
        metadata: FileMetadata,
        file_path: PathBuf,
    ) -> Self {
        let now = SystemTime::now();
        Self {
            transfer_id: Uuid::new_v4(),
            peer_id,
            direction: TransferDirection::Upload,
            metadata,
            status: TransferStatus::Pending,
            file_path,
            received_chunks: std::collections::HashSet::new(),
            progress: 0.0,
            created_at: now,
            last_activity: now,
            error_message: None,
        }
    }
    
    pub fn new_download(
        peer_id: PeerId,
        metadata: FileMetadata,
        file_path: PathBuf,
    ) -> Self {
        let now = SystemTime::now();
        Self {
            transfer_id: Uuid::new_v4(),
            peer_id,
            direction: TransferDirection::Download,
            metadata,
            status: TransferStatus::Pending,
            file_path,
            received_chunks: std::collections::HashSet::new(),
            progress: 0.0,
            created_at: now,
            last_activity: now,
            error_message: None,
        }
    }
    
    pub fn update_progress(&mut self) {
        if self.metadata.chunk_count > 0 {
            self.progress = (self.received_chunks.len() as f64) / (self.metadata.chunk_count as f64) * 100.0;
        }
        self.last_activity = SystemTime::now();
    }
    
    pub fn mark_chunk_received(&mut self, chunk_index: u32) {
        self.received_chunks.insert(chunk_index);
        self.update_progress();
        
        if self.received_chunks.len() == self.metadata.chunk_count as usize {
            self.status = TransferStatus::Completed;
        }
    }
    
    pub fn is_chunk_received(&self, chunk_index: u32) -> bool {
        self.received_chunks.contains(&chunk_index)
    }
    
    pub fn get_missing_chunks(&self) -> Vec<u32> {
        (0..self.metadata.chunk_count)
            .filter(|&i| !self.received_chunks.contains(&i))
            .collect()
    }
    
    pub fn set_error(&mut self, error: String) {
        self.status = TransferStatus::Failed;
        self.error_message = Some(error);
        self.last_activity = SystemTime::now();
    }
    
    pub fn cancel(&mut self) {
        self.status = TransferStatus::Cancelled;
        self.last_activity = SystemTime::now();
    }
    
    pub fn is_active(&self) -> bool {
        matches!(self.status, TransferStatus::Pending | TransferStatus::InProgress)
    }
    
    pub fn is_complete(&self) -> bool {
        self.status == TransferStatus::Completed
    }
    
    pub fn is_failed(&self) -> bool {
        matches!(self.status, TransferStatus::Failed | TransferStatus::Cancelled)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum FileTransferMessage {
    TransferRequest {
        transfer_id: Uuid,
        metadata: FileMetadata,
    },
    TransferResponse {
        transfer_id: Uuid,
        accepted: bool,
        reason: Option<String>,
    },
    ChunkRequest {
        transfer_id: Uuid,
        chunk_index: u32,
    },
    ChunkData {
        chunk: FileChunk,
    },
    TransferComplete {
        transfer_id: Uuid,
        file_hash: [u8; 32],
    },
    TransferCancel {
        transfer_id: Uuid,
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_metadata_creation() {
        let metadata = FileMetadata::new(
            "test.txt".to_string(),
            1000,
            [1u8; 32],
            256,
        );
        
        assert_eq!(metadata.name, "test.txt");
        assert_eq!(metadata.size, 1000);
        assert_eq!(metadata.chunk_size, 256);
        assert_eq!(metadata.chunk_count, 4); // ceil(1000/256) = 4
    }

    #[test]
    fn test_file_chunk_creation_and_verification() {
        let transfer_id = Uuid::new_v4();
        let data = vec![1, 2, 3, 4, 5];
        let chunk = FileChunk::new(transfer_id, 0, data.clone());
        
        assert_eq!(chunk.transfer_id, transfer_id);
        assert_eq!(chunk.chunk_index, 0);
        assert_eq!(chunk.data, data);
        assert!(chunk.verify_integrity());
    }

    #[test]
    fn test_file_chunk_integrity_verification() {
        let transfer_id = Uuid::new_v4();
        let data = vec![1, 2, 3, 4, 5];
        let mut chunk = FileChunk::new(transfer_id, 0, data);
        
        assert!(chunk.verify_integrity());
        
        // Corrupt the data
        chunk.data[0] = 99;
        assert!(!chunk.verify_integrity());
    }

    #[test]
    fn test_transfer_state_creation() {
        let peer_id = PeerId::new("test_peer".to_string());
        let metadata = FileMetadata::new("test.txt".to_string(), 1000, [1u8; 32], 256);
        let file_path = PathBuf::from("/tmp/test.txt");
        
        let upload_state = TransferState::new_upload(peer_id.clone(), metadata.clone(), file_path.clone());
        assert_eq!(upload_state.direction, TransferDirection::Upload);
        assert_eq!(upload_state.status, TransferStatus::Pending);
        assert_eq!(upload_state.progress, 0.0);
        
        let download_state = TransferState::new_download(peer_id, metadata, file_path);
        assert_eq!(download_state.direction, TransferDirection::Download);
        assert_eq!(download_state.status, TransferStatus::Pending);
    }

    #[test]
    fn test_transfer_state_progress_tracking() {
        let peer_id = PeerId::new("test_peer".to_string());
        let metadata = FileMetadata::new("test.txt".to_string(), 1000, [1u8; 32], 256);
        let file_path = PathBuf::from("/tmp/test.txt");
        
        let mut state = TransferState::new_download(peer_id, metadata, file_path);
        
        assert_eq!(state.progress, 0.0);
        assert!(!state.is_chunk_received(0));
        
        state.mark_chunk_received(0);
        assert!(state.is_chunk_received(0));
        assert_eq!(state.progress, 25.0); // 1/4 chunks = 25%
        
        state.mark_chunk_received(1);
        state.mark_chunk_received(2);
        state.mark_chunk_received(3);
        
        assert_eq!(state.progress, 100.0);
        assert!(state.is_complete());
    }

    #[test]
    fn test_transfer_state_missing_chunks() {
        let peer_id = PeerId::new("test_peer".to_string());
        let metadata = FileMetadata::new("test.txt".to_string(), 1000, [1u8; 32], 256);
        let file_path = PathBuf::from("/tmp/test.txt");
        
        let mut state = TransferState::new_download(peer_id, metadata, file_path);
        
        let missing = state.get_missing_chunks();
        assert_eq!(missing, vec![0, 1, 2, 3]);
        
        state.mark_chunk_received(1);
        state.mark_chunk_received(3);
        
        let missing = state.get_missing_chunks();
        assert_eq!(missing, vec![0, 2]);
    }

    #[test]
    fn test_transfer_state_error_handling() {
        let peer_id = PeerId::new("test_peer".to_string());
        let metadata = FileMetadata::new("test.txt".to_string(), 1000, [1u8; 32], 256);
        let file_path = PathBuf::from("/tmp/test.txt");
        
        let mut state = TransferState::new_download(peer_id, metadata, file_path);
        
        assert!(state.is_active());
        assert!(!state.is_failed());
        
        state.set_error("Network error".to_string());
        assert!(!state.is_active());
        assert!(state.is_failed());
        assert_eq!(state.error_message, Some("Network error".to_string()));
    }

    #[test]
    fn test_transfer_state_cancellation() {
        let peer_id = PeerId::new("test_peer".to_string());
        let metadata = FileMetadata::new("test.txt".to_string(), 1000, [1u8; 32], 256);
        let file_path = PathBuf::from("/tmp/test.txt");
        
        let mut state = TransferState::new_download(peer_id, metadata, file_path);
        
        assert!(state.is_active());
        
        state.cancel();
        assert!(!state.is_active());
        assert!(state.is_failed());
        assert_eq!(state.status, TransferStatus::Cancelled);
    }
}