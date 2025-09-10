use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use uuid::Uuid;
use ring::digest;

use crate::file_transfer::types::{
    FileMetadata, FileChunk, TransferState, TransferStatus, TransferDirection,
    FileTransferMessage,
};
use crate::messaging::types::PeerId;
use crate::utils::errors::{AppError, FileTransferError};

pub struct FileTransferManager {
    active_transfers: Arc<Mutex<HashMap<Uuid, TransferState>>>,
    max_file_size: u64,
    chunk_size: u32,
    transfer_sender: mpsc::Sender<(PeerId, FileTransferMessage)>,
    transfer_receiver: mpsc::Receiver<(PeerId, FileTransferMessage)>,
    progress_callbacks: Vec<Box<dyn Fn(Uuid, f64) + Send + Sync>>,
}

impl FileTransferManager {
    pub fn new(max_file_size: u64, chunk_size: u32) -> (Self, mpsc::Receiver<(PeerId, FileTransferMessage)>, mpsc::Sender<(PeerId, FileTransferMessage)>) {
        let (transfer_sender, outbound_receiver) = mpsc::channel(100);
        let (inbound_sender, transfer_receiver) = mpsc::channel(100);
        
        let manager = Self {
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            max_file_size,
            chunk_size,
            transfer_sender,
            transfer_receiver,
            progress_callbacks: Vec::new(),
        };
        
        (manager, outbound_receiver, inbound_sender)
    }
    
    pub fn add_progress_callback(&mut self, callback: Box<dyn Fn(Uuid, f64) + Send + Sync>) {
        self.progress_callbacks.push(callback);
    }
    
    pub async fn send_file<P: AsRef<Path>>(&mut self, peer_id: PeerId, file_path: P) -> Result<Uuid, AppError> {
        let file_path = file_path.as_ref();
        
        // Validate file exists and get metadata
        let file = File::open(file_path)
            .map_err(|_| FileTransferError::FileNotFound(file_path.display().to_string()))?;
        
        let file_size = file.metadata()
            .map_err(|e| FileTransferError::InvalidChunk(format!("Failed to get file metadata: {}", e)))?
            .len();
        
        if file_size > self.max_file_size {
            return Err(FileTransferError::FileTooLarge(file_size).into());
        }
        
        // Calculate file hash
        let file_hash = self.calculate_file_hash(file_path)?;
        
        // Create metadata
        let metadata = FileMetadata::new(
            file_path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string(),
            file_size,
            file_hash,
            self.chunk_size,
        );
        
        // Create transfer state
        let transfer_state = TransferState::new_upload(peer_id.clone(), metadata.clone(), file_path.to_path_buf());
        let transfer_id = transfer_state.transfer_id;
        
        // Store transfer state
        {
            let mut transfers = self.active_transfers.lock().unwrap();
            transfers.insert(transfer_id, transfer_state);
        }
        
        // Send transfer request
        let request = FileTransferMessage::TransferRequest {
            transfer_id,
            metadata,
        };
        
        self.transfer_sender.send((peer_id, request)).await
            .map_err(|e| FileTransferError::TransferInterrupted)?;
        
        Ok(transfer_id)
    }
    
    pub async fn receive_file<P: AsRef<Path>>(&mut self, transfer_id: Uuid, save_path: P) -> Result<(), AppError> {
        let save_path = save_path.as_ref();
        
        // Get transfer state
        let (peer_id, metadata) = {
            let mut transfers = self.active_transfers.lock().unwrap();
            let transfer = transfers.get_mut(&transfer_id)
                .ok_or_else(|| FileTransferError::InvalidChunk("Transfer not found".to_string()))?;
            
            transfer.status = TransferStatus::InProgress;
            (transfer.peer_id.clone(), transfer.metadata.clone())
        };
        
        // Create the file
        File::create(save_path)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Failed to create file: {}", e)))?;
        
        // Request all chunks
        for chunk_index in 0..metadata.chunk_count {
            let request = FileTransferMessage::ChunkRequest {
                transfer_id,
                chunk_index,
            };
            
            self.transfer_sender.send((peer_id.clone(), request)).await
                .map_err(|_| FileTransferError::TransferInterrupted)?;
        }
        
        Ok(())
    }
    
    pub async fn process_transfer_message(&mut self, peer_id: PeerId, message: FileTransferMessage) -> Result<(), AppError> {
        match message {
            FileTransferMessage::TransferRequest { transfer_id, metadata } => {
                self.handle_transfer_request(peer_id, transfer_id, metadata).await
            }
            FileTransferMessage::TransferResponse { transfer_id, accepted, reason } => {
                self.handle_transfer_response(transfer_id, accepted, reason).await
            }
            FileTransferMessage::ChunkRequest { transfer_id, chunk_index } => {
                self.handle_chunk_request(peer_id, transfer_id, chunk_index).await
            }
            FileTransferMessage::ChunkData { chunk } => {
                self.handle_chunk_data(chunk).await
            }
            FileTransferMessage::TransferComplete { transfer_id, file_hash } => {
                self.handle_transfer_complete(transfer_id, file_hash).await
            }
            FileTransferMessage::TransferCancel { transfer_id, reason } => {
                self.handle_transfer_cancel(transfer_id, reason).await
            }
        }
    }
    
    async fn handle_transfer_request(&mut self, peer_id: PeerId, transfer_id: Uuid, metadata: FileMetadata) -> Result<(), AppError> {
        // Check if file size is acceptable
        let accepted = metadata.size <= self.max_file_size;
        let reason = if !accepted {
            Some("File too large".to_string())
        } else {
            None
        };
        
        if accepted {
            // Create download transfer state
            let download_path = std::path::PathBuf::from(format!("downloads/{}", metadata.name));
            let transfer_state = TransferState::new_download(peer_id.clone(), metadata, download_path);
            
            let mut transfers = self.active_transfers.lock().unwrap();
            transfers.insert(transfer_id, transfer_state);
        }
        
        // Send response
        let response = FileTransferMessage::TransferResponse {
            transfer_id,
            accepted,
            reason,
        };
        
        self.transfer_sender.send((peer_id, response)).await
            .map_err(|_| FileTransferError::TransferInterrupted)?;
        
        Ok(())
    }
    
    async fn handle_transfer_response(&mut self, transfer_id: Uuid, accepted: bool, reason: Option<String>) -> Result<(), AppError> {
        let mut transfers = self.active_transfers.lock().unwrap();
        if let Some(transfer) = transfers.get_mut(&transfer_id) {
            if accepted {
                transfer.status = TransferStatus::InProgress;
            } else {
                let error_msg = reason.unwrap_or_else(|| "Transfer rejected".to_string());
                transfer.set_error(error_msg);
            }
        }
        Ok(())
    }
    
    async fn handle_chunk_request(&mut self, peer_id: PeerId, transfer_id: Uuid, chunk_index: u32) -> Result<(), AppError> {
        let chunk_data = {
            let transfers = self.active_transfers.lock().unwrap();
            let transfer = transfers.get(&transfer_id)
                .ok_or_else(|| FileTransferError::InvalidChunk("Transfer not found".to_string()))?;
            
            if transfer.direction != TransferDirection::Upload {
                return Err(FileTransferError::InvalidChunk("Not an upload transfer".to_string()).into());
            }
            
            self.read_file_chunk(&transfer.file_path, chunk_index, transfer.metadata.chunk_size)?
        };
        
        let chunk = FileChunk::new(transfer_id, chunk_index, chunk_data);
        let message = FileTransferMessage::ChunkData { chunk };
        
        self.transfer_sender.send((peer_id, message)).await
            .map_err(|_| FileTransferError::TransferInterrupted)?;
        
        Ok(())
    }
    
    async fn handle_chunk_data(&mut self, chunk: FileChunk) -> Result<(), AppError> {
        // Verify chunk integrity
        if !chunk.verify_integrity() {
            return Err(FileTransferError::IntegrityCheckFailed.into());
        }
        
        let progress = {
            let mut transfers = self.active_transfers.lock().unwrap();
            let transfer = transfers.get_mut(&chunk.transfer_id)
                .ok_or_else(|| FileTransferError::InvalidChunk("Transfer not found".to_string()))?;
            
            // Write chunk to file
            self.write_file_chunk(&transfer.file_path, &chunk)?;
            
            // Update transfer state
            transfer.mark_chunk_received(chunk.chunk_index);
            transfer.progress
        };
        
        // Notify progress callbacks
        for callback in &self.progress_callbacks {
            callback(chunk.transfer_id, progress);
        }
        
        Ok(())
    }
    
    async fn handle_transfer_complete(&mut self, transfer_id: Uuid, file_hash: [u8; 32]) -> Result<(), AppError> {
        let mut transfers = self.active_transfers.lock().unwrap();
        if let Some(transfer) = transfers.get_mut(&transfer_id) {
            // Verify file integrity
            let computed_hash = self.calculate_file_hash(&transfer.file_path)?;
            if computed_hash == file_hash {
                transfer.status = TransferStatus::Completed;
            } else {
                transfer.set_error("File integrity check failed".to_string());
            }
        }
        Ok(())
    }
    
    async fn handle_transfer_cancel(&mut self, transfer_id: Uuid, reason: String) -> Result<(), AppError> {
        let mut transfers = self.active_transfers.lock().unwrap();
        if let Some(transfer) = transfers.get_mut(&transfer_id) {
            transfer.set_error(format!("Transfer cancelled: {}", reason));
        }
        Ok(())
    }
    
    fn read_file_chunk(&self, file_path: &Path, chunk_index: u32, chunk_size: u32) -> Result<Vec<u8>, AppError> {
        let mut file = File::open(file_path)
            .map_err(|_| FileTransferError::FileNotFound(file_path.display().to_string()))?;
        
        let offset = chunk_index as u64 * chunk_size as u64;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| FileTransferError::InvalidChunk(format!("Seek failed: {}", e)))?;
        
        let mut buffer = vec![0u8; chunk_size as usize];
        let bytes_read = file.read(&mut buffer)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Read failed: {}", e)))?;
        
        buffer.truncate(bytes_read);
        Ok(buffer)
    }
    
    fn write_file_chunk(&self, file_path: &Path, chunk: &FileChunk) -> Result<(), AppError> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .open(file_path)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Failed to open file: {}", e)))?;
        
        let offset = chunk.chunk_index as u64 * chunk.data.len() as u64;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| FileTransferError::InvalidChunk(format!("Seek failed: {}", e)))?;
        
        file.write_all(&chunk.data)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Write failed: {}", e)))?;
        
        Ok(())
    }
    
    fn calculate_file_hash(&self, file_path: &Path) -> Result<[u8; 32], AppError> {
        let mut file = File::open(file_path)
            .map_err(|_| FileTransferError::FileNotFound(file_path.display().to_string()))?;
        
        let mut context = digest::Context::new(&digest::SHA256);
        let mut buffer = [0u8; 8192];
        
        loop {
            let bytes_read = file.read(&mut buffer)
                .map_err(|e| FileTransferError::InvalidChunk(format!("Read failed: {}", e)))?;
            
            if bytes_read == 0 {
                break;
            }
            
            context.update(&buffer[..bytes_read]);
        }
        
        let digest = context.finish();
        let mut hash = [0u8; 32];
        hash.copy_from_slice(digest.as_ref());
        Ok(hash)
    }
    
    pub fn get_transfer_status(&self, transfer_id: &Uuid) -> Option<TransferStatus> {
        let transfers = self.active_transfers.lock().unwrap();
        transfers.get(transfer_id).map(|t| t.status.clone())
    }
    
    pub fn get_transfer_progress(&self, transfer_id: &Uuid) -> Option<f64> {
        let transfers = self.active_transfers.lock().unwrap();
        transfers.get(transfer_id).map(|t| t.progress)
    }
    
    pub fn cancel_transfer(&self, transfer_id: &Uuid) -> Result<(), AppError> {
        let mut transfers = self.active_transfers.lock().unwrap();
        if let Some(transfer) = transfers.get_mut(transfer_id) {
            transfer.cancel();
            Ok(())
        } else {
            Err(FileTransferError::InvalidChunk("Transfer not found".to_string()).into())
        }
    }
    
    pub fn cleanup_completed_transfers(&self) {
        let mut transfers = self.active_transfers.lock().unwrap();
        transfers.retain(|_, transfer| transfer.is_active());
    }
    
    pub fn get_active_transfer_count(&self) -> usize {
        let transfers = self.active_transfers.lock().unwrap();
        transfers.values().filter(|t| t.is_active()).count()
    }
    
    pub fn get_all_transfers(&self) -> Vec<(Uuid, TransferStatus, f64)> {
        let transfers = self.active_transfers.lock().unwrap();
        transfers.iter()
            .map(|(id, transfer)| (*id, transfer.status.clone(), transfer.progress))
            .collect()
    }
}// 
// Resume functionality implementation
impl FileTransferManager {
    pub async fn resume_transfer(&mut self, transfer_id: Uuid) -> Result<(), AppError> {
        let (peer_id, missing_chunks) = {
            let mut transfers = self.active_transfers.lock().unwrap();
            let transfer = transfers.get_mut(&transfer_id)
                .ok_or_else(|| FileTransferError::InvalidChunk("Transfer not found".to_string()))?;
            
            if !transfer.is_failed() && transfer.status != TransferStatus::Pending {
                return Err(FileTransferError::InvalidChunk("Transfer is not resumable".to_string()).into());
            }
            
            transfer.status = TransferStatus::InProgress;
            let missing = transfer.get_missing_chunks();
            (transfer.peer_id.clone(), missing)
        };
        
        // Request missing chunks
        for chunk_index in missing_chunks {
            let request = FileTransferMessage::ChunkRequest {
                transfer_id,
                chunk_index,
            };
            
            self.transfer_sender.send((peer_id.clone(), request)).await
                .map_err(|_| FileTransferError::TransferInterrupted)?;
        }
        
        Ok(())
    }
    
    pub fn save_transfer_state(&self, transfer_id: &Uuid, state_file: &Path) -> Result<(), AppError> {
        let transfers = self.active_transfers.lock().unwrap();
        let transfer = transfers.get(transfer_id)
            .ok_or_else(|| FileTransferError::InvalidChunk("Transfer not found".to_string()))?;
        
        let serialized = bincode::serialize(transfer)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Serialization failed: {}", e)))?;
        
        std::fs::write(state_file, serialized)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Failed to save state: {}", e)))?;
        
        Ok(())
    }
    
    pub fn load_transfer_state(&mut self, state_file: &Path) -> Result<Uuid, AppError> {
        let data = std::fs::read(state_file)
            .map_err(|_| FileTransferError::FileNotFound(state_file.display().to_string()))?;
        
        let transfer: TransferState = bincode::deserialize(&data)
            .map_err(|e| FileTransferError::InvalidChunk(format!("Deserialization failed: {}", e)))?;
        
        let transfer_id = transfer.transfer_id;
        
        let mut transfers = self.active_transfers.lock().unwrap();
        transfers.insert(transfer_id, transfer);
        
        Ok(transfer_id)
    }
    
    pub async fn retry_failed_chunks(&mut self, transfer_id: Uuid, max_retries: u32) -> Result<(), AppError> {
        let (peer_id, missing_chunks) = {
            let transfers = self.active_transfers.lock().unwrap();
            let transfer = transfers.get(&transfer_id)
                .ok_or_else(|| FileTransferError::InvalidChunk("Transfer not found".to_string()))?;
            
            let missing = transfer.get_missing_chunks();
            (transfer.peer_id.clone(), missing)
        };
        
        for chunk_index in missing_chunks {
            for retry in 0..max_retries {
                let request = FileTransferMessage::ChunkRequest {
                    transfer_id,
                    chunk_index,
                };
                
                match self.transfer_sender.send((peer_id.clone(), request)).await {
                    Ok(_) => break,
                    Err(_) if retry < max_retries - 1 => {
                        tokio::time::sleep(tokio::time::Duration::from_millis(100 * (retry + 1) as u64)).await;
                        continue;
                    }
                    Err(_) => return Err(FileTransferError::TransferInterrupted.into()),
                }
            }
        }
        
        Ok(())
    }
    
    pub fn get_resumable_transfers(&self) -> Vec<Uuid> {
        let transfers = self.active_transfers.lock().unwrap();
        transfers.iter()
            .filter(|(_, transfer)| {
                transfer.is_failed() || 
                (transfer.status == TransferStatus::Pending && !transfer.received_chunks.is_empty())
            })
            .map(|(id, _)| *id)
            .collect()
    }
    
    pub fn estimate_remaining_time(&self, transfer_id: &Uuid) -> Option<std::time::Duration> {
        let transfers = self.active_transfers.lock().unwrap();
        let transfer = transfers.get(transfer_id)?;
        
        if transfer.progress <= 0.0 {
            return None;
        }
        
        let elapsed = transfer.created_at.elapsed().ok()?;
        let total_estimated = elapsed.as_secs_f64() / (transfer.progress / 100.0);
        let remaining = total_estimated - elapsed.as_secs_f64();
        
        if remaining > 0.0 {
            Some(std::time::Duration::from_secs_f64(remaining))
        } else {
            None
        }
    }
    
    pub fn get_transfer_bandwidth(&self, transfer_id: &Uuid) -> Option<f64> {
        let transfers = self.active_transfers.lock().unwrap();
        let transfer = transfers.get(transfer_id)?;
        
        let elapsed = transfer.created_at.elapsed().ok()?.as_secs_f64();
        if elapsed <= 0.0 {
            return None;
        }
        
        let bytes_transferred = (transfer.progress / 100.0) * transfer.metadata.size as f64;
        Some(bytes_transferred / elapsed) // bytes per second
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::io::Write;

    fn create_test_file(dir: &TempDir, name: &str, content: &[u8]) -> std::path::PathBuf {
        let file_path = dir.path().join(name);
        let mut file = File::create(&file_path).unwrap();
        file.write_all(content).unwrap();
        file_path
    }

    #[test]
    fn test_file_transfer_manager_creation() {
        let (manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024 * 1024, 256);
        assert_eq!(manager.max_file_size, 1024 * 1024);
        assert_eq!(manager.chunk_size, 256);
        assert_eq!(manager.get_active_transfer_count(), 0);
    }

    #[tokio::test]
    async fn test_send_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_content = b"Hello, world! This is a test file.";
        let file_path = create_test_file(&temp_dir, "test.txt", file_content);
        
        let (mut manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 256);
        let peer_id = PeerId::new("test_peer".to_string());
        
        let result = manager.send_file(peer_id, &file_path).await;
        assert!(result.is_ok());
        
        let transfer_id = result.unwrap();
        assert_eq!(manager.get_active_transfer_count(), 1);
        
        let status = manager.get_transfer_status(&transfer_id);
        assert_eq!(status, Some(TransferStatus::Pending));
    }

    #[tokio::test]
    async fn test_file_too_large() {
        let temp_dir = TempDir::new().unwrap();
        let file_content = vec![0u8; 2048]; // 2KB file
        let file_path = create_test_file(&temp_dir, "large.txt", &file_content);
        
        let (mut manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 256); // 1KB limit
        let peer_id = PeerId::new("test_peer".to_string());
        
        let result = manager.send_file(peer_id, &file_path).await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::FileTransfer(FileTransferError::FileTooLarge(_))));
    }

    #[test]
    fn test_file_hash_calculation() {
        let temp_dir = TempDir::new().unwrap();
        let file_content = b"Hello, world!";
        let file_path = create_test_file(&temp_dir, "test.txt", file_content);
        
        let (manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 256);
        let hash1 = manager.calculate_file_hash(&file_path).unwrap();
        let hash2 = manager.calculate_file_hash(&file_path).unwrap();
        
        assert_eq!(hash1, hash2); // Same file should produce same hash
    }

    #[test]
    fn test_read_file_chunk() {
        let temp_dir = TempDir::new().unwrap();
        let file_content = b"Hello, world! This is a longer test file for chunking.";
        let file_path = create_test_file(&temp_dir, "test.txt", file_content);
        
        let (manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 10);
        
        let chunk0 = manager.read_file_chunk(&file_path, 0, 10).unwrap();
        assert_eq!(chunk0, b"Hello, wor");
        
        let chunk1 = manager.read_file_chunk(&file_path, 1, 10).unwrap();
        assert_eq!(chunk1, b"ld! This i");
    }

    #[test]
    fn test_transfer_cancellation() {
        let (manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 256);
        let transfer_id = Uuid::new_v4();
        
        // Add a dummy transfer
        {
            let mut transfers = manager.active_transfers.lock().unwrap();
            let peer_id = PeerId::new("test_peer".to_string());
            let metadata = FileMetadata::new("test.txt".to_string(), 100, [0u8; 32], 256);
            let transfer = TransferState::new_download(peer_id, metadata, std::path::PathBuf::from("test.txt"));
            transfers.insert(transfer_id, transfer);
        }
        
        assert_eq!(manager.get_transfer_status(&transfer_id), Some(TransferStatus::Pending));
        
        let result = manager.cancel_transfer(&transfer_id);
        assert!(result.is_ok());
        assert_eq!(manager.get_transfer_status(&transfer_id), Some(TransferStatus::Cancelled));
    }

    #[test]
    fn test_cleanup_completed_transfers() {
        let (manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 256);
        
        // Add transfers with different statuses
        {
            let mut transfers = manager.active_transfers.lock().unwrap();
            let peer_id = PeerId::new("test_peer".to_string());
            let metadata = FileMetadata::new("test.txt".to_string(), 100, [0u8; 32], 256);
            
            let mut completed_transfer = TransferState::new_download(peer_id.clone(), metadata.clone(), std::path::PathBuf::from("test1.txt"));
            completed_transfer.status = TransferStatus::Completed;
            transfers.insert(Uuid::new_v4(), completed_transfer);
            
            let active_transfer = TransferState::new_download(peer_id, metadata, std::path::PathBuf::from("test2.txt"));
            transfers.insert(Uuid::new_v4(), active_transfer);
        }
        
        assert_eq!(manager.active_transfers.lock().unwrap().len(), 2);
        manager.cleanup_completed_transfers();
        assert_eq!(manager.get_active_transfer_count(), 1);
    }

    #[test]
    fn test_get_resumable_transfers() {
        let (manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024, 256);
        
        // Add transfers with different statuses
        {
            let mut transfers = manager.active_transfers.lock().unwrap();
            let peer_id = PeerId::new("test_peer".to_string());
            let metadata = FileMetadata::new("test.txt".to_string(), 100, [0u8; 32], 256);
            
            let mut failed_transfer = TransferState::new_download(peer_id.clone(), metadata.clone(), std::path::PathBuf::from("test1.txt"));
            failed_transfer.status = TransferStatus::Failed;
            let failed_id = failed_transfer.transfer_id;
            transfers.insert(failed_id, failed_transfer);
            
            let mut partial_transfer = TransferState::new_download(peer_id, metadata, std::path::PathBuf::from("test2.txt"));
            partial_transfer.mark_chunk_received(0); // Has some progress
            let partial_id = partial_transfer.transfer_id;
            transfers.insert(partial_id, partial_transfer);
        }
        
        let resumable = manager.get_resumable_transfers();
        assert_eq!(resumable.len(), 1); // Only the failed transfer is resumable
    }
}