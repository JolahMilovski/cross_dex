// v4_pool_discover.rs
use std::{collections::HashMap, sync::Arc, fs, path::Path};
use tokio::time::{sleep, Duration};
use ethers::{
    abi::RawLog, prelude::*, providers::Provider, types::{Filter, H256, Log, U256}, utils::keccak256
};
use serde::{Deserialize, Serialize};
use tracing::{info, warn, debug, error};
use ethers::contract::EthEvent;

abigen!(
    IPoolManager,
    r#"[
        event Initialize(bytes32 indexed id, address indexed currency0, address indexed currency1, uint24 fee, int24 tickSpacing, address hooks, uint160 sqrtPriceX96, int24 tick)
    ]"#
);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V4DiscoveredPool {
    pub pool_id: String,
    pub currency0: Address,
    pub currency1: Address,
    pub fee: u32,
    pub tick_spacing: i32,
    pub hooks: Address,
    pub sqrt_price_x96: U256,
    pub tick: i32,
    pub block_number: u64,
    pub transaction_hash: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct V4PoolRegistry {
    pub uniswap_v4: HashMap<String, V4DiscoveredPool>,
    pub last_scanned_block: u64,
}

impl V4PoolRegistry {
    pub fn new() -> Self {
        Self {
            uniswap_v4: HashMap::new(),
            last_scanned_block: 0,
        }
    }

    pub fn total_pools(&self) -> usize {
        self.uniswap_v4.len()
    }
}

pub struct V4PoolDiscoverer {
    uniswap_pool_manager: Address,
    provider: Arc<Provider<Ws>>,
}

impl V4PoolDiscoverer {
    pub fn new(provider: Arc<Provider<Ws>>) -> Self {
        info!("🛠️ Инициализация V4PoolDiscoverer...");
        
        let uniswap_pool_manager = std::env::var("UNISWAP_V4_POOL_MANAGER")
            .expect("UNISWAP_V4_POOL_MANAGER not set")
            .parse()
            .unwrap();
        
        info!("🏭 Uniswap V4 PoolManager: {}", uniswap_pool_manager);
        
        Self {
            uniswap_pool_manager,
            provider,
        }
    }

    async fn scan_uniswap_v4(
        &self,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<V4DiscoveredPool>, Box<dyn std::error::Error>> {
        info!("🔵 UNISWAP V4: запуск сканирования блоков {}-{}", from_block, to_block);
        
        let total_blocks = to_block - from_block + 1;
        let batch_size = 100000;
        let mut all_pools = Vec::new();
        let mut current_block = from_block;
        let mut processed_blocks = 0;

        while current_block <= to_block {
            let batch_end = std::cmp::min(current_block + batch_size - 1, to_block);

            match self.scan_uniswap_v4_batch(current_block, batch_end).await {
                Ok(mut pools) => {
                    all_pools.append(&mut pools);
                    if !pools.is_empty() {
                        info!("✅ Блоки {}-{}: найдено {} пулов", current_block, batch_end, pools.len());
                    }
                }
                Err(e) => {
                    error!("❌ Ошибка при сканировании {}-{}: {}", current_block, batch_end, e);
                }
            }

            let blocks_processed = batch_end - current_block + 1;
            processed_blocks += blocks_processed;
            let progress = (processed_blocks as f64 / total_blocks as f64) * 100.0;
            
            info!(
                "📊 UNISWAP V4: {:.2}% [{}/{} блоков] найдено пулов: {}", 
                progress, processed_blocks, total_blocks, all_pools.len()
            );

            current_block = batch_end + 1;
            sleep(Duration::from_millis(300)).await;
        }

        info!("🎉 UNISWAP V4: сканирование завершено! Найдено {} пулов", all_pools.len());
        Ok(all_pools)
    }


    

    async fn scan_uniswap_v4_batch(
        &self,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<V4DiscoveredPool>, Box<dyn std::error::Error>> {
        debug!("🔍 Запрос логов Initialize в блоках {}-{}", from_block, to_block);
    
        let initialize_topic = H256::from_slice(&keccak256(
            b"Initialize(bytes32,address,address,uint24,int24,address,uint160,int24)"
        ));
    
        let filter = Filter::new()
            .address(self.uniswap_pool_manager)
            .topic0(initialize_topic)
            .from_block(from_block)
            .to_block(to_block);
    
        let logs: Vec<Log> = self.provider.get_logs(&filter).await?;
    
        let mut pools = Vec::new();
        for log in logs {
            let raw_log = RawLog {
                topics: log.topics.clone(),
                data: log.data.to_vec(),
            };
    
            match <InitializeFilter as EthEvent>::decode_log(&raw_log) {
                Ok(event) => {
                    let pool = V4DiscoveredPool {
                        pool_id: format!("{:x}", H256::from(event.id)),
                        currency0: event.currency_0,
                        currency1: event.currency_1,
                        fee: event.fee,
                        tick_spacing: event.tick_spacing,
                        hooks: event.hooks,
                        sqrt_price_x96: event.sqrt_price_x96.into(),
                        tick: event.tick,
                        block_number: log.block_number.unwrap().as_u64(),
                        transaction_hash: format!("{:x}", log.transaction_hash.unwrap()),
                    };
                    pools.push(pool);
                }
                Err(e) => {
                    warn!("⚠️ Не удалось декодировать Initialize: {}", e);
                }
            }
        }
    
        Ok(pools)
    }




    pub async fn start_uniswap_v4_discover(
        provider: Arc<Provider<Ws>>,
        start_block: u64,
        force_full_scan: bool,
    ) -> Result<V4PoolRegistry, Box<dyn std::error::Error>> {
        info!("🚀 ЗАПУСК СКАНИРОВАНИЯ UNISWAP V4 ПУЛОВ");
        
        let discoverer = Self::new(provider);
        let mut registry = Self::load_registry_from_file("v4_pools.json")?;

        if force_full_scan {
            info!("🔄 ПРИНУДИТЕЛЬНОЕ ПОЛНОЕ СКАНИРОВАНИЕ UNISWAP V4");
            registry.last_scanned_block = 0;
        }

        let current_block = discoverer.provider.get_block_number().await?.as_u64();
        let scan_from_block = if registry.last_scanned_block == 0 {
            start_block
        } else {
            registry.last_scanned_block + 1
        };

        if scan_from_block > current_block {
            info!("✅ Нет новых блоков для сканирования");
            return Ok(registry);
        }

        info!("📡 Сканирование с блока {} до {} (всего блоков: {})", 
              scan_from_block, current_block, current_block - scan_from_block + 1);

        let pools = discoverer.scan_uniswap_v4(scan_from_block, current_block).await?;
        
        for pool in pools {
            registry.uniswap_v4.insert(pool.pool_id.clone(), pool);
        }
        registry.last_scanned_block = current_block;

        Self::upsert_pool(&registry)?;
        info!("🎉 UNISWAP V4: завершено! Всего пулов: {}", registry.uniswap_v4.len());
        
        Ok(registry)
    }

    fn upsert_pool(registry: &V4PoolRegistry) -> Result<(), Box<dyn std::error::Error>> {
        info!("💾 UPSERT: обновление реестра V4 с учётом файла на диске...");
        
        let mut existing_registry = Self::load_registry_from_file("v4_pools.json")?;
        
        for (pool_id, pool) in &registry.uniswap_v4 {
            existing_registry.uniswap_v4.insert(pool_id.clone(), pool.clone());
        }
        
        if registry.last_scanned_block > existing_registry.last_scanned_block {
            existing_registry.last_scanned_block = registry.last_scanned_block;
        }
        
        Self::save_registry_to_file(&existing_registry, "v4_pools.json")?;
        info!("✅ UPSERT завершён. Всего пулов: {}", existing_registry.total_pools());
        Ok(())
    }

    fn save_registry_to_file(
        registry: &V4PoolRegistry,
        filename: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let json = serde_json::to_string_pretty(registry)?;
        fs::write(filename, json)?;
        info!("💾 Реестр V4 сохранён в {}", filename);
        Ok(())
    }

    fn load_registry_from_file(
        filename: &str,
    ) -> Result<V4PoolRegistry, Box<dyn std::error::Error>> {
        if !Path::new(filename).exists() {
            info!("📂 Файл {} не найден, создаём новый реестр", filename);
            return Ok(V4PoolRegistry::new());
        }
        let content = fs::read_to_string(filename)?;
        let registry: V4PoolRegistry = serde_json::from_str(&content)?;
        info!("📂 Реестр V4 загружен из {} (пулов: {})", filename, registry.total_pools());
        Ok(registry)
    }
}