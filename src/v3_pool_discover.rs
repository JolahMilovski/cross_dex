use ethers::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::collections::{HashMap};
use std::fs;
use tracing::{info, warn, debug};


abigen!(
    IUniswapV3Factory,
    r#"[
        event PoolCreated(address indexed token0, address indexed token1, uint24 indexed fee, int24 tickSpacing, address pool)
    ]"#
);

abigen!(
    IPancakeV3Factory, 
    r#"[
        event PoolCreated(address indexed token0, address indexed token1, uint24 indexed fee, int24 tickSpacing, address pool)
    ]"#
);

abigen!(
    ISushiSwapV3Factory,
    r#"[
        event PoolCreated(address indexed token0, address indexed token1, uint24 indexed fee, int24 tickSpacing, address pool)
    ]"#
);

abigen!(
    ICamelotV3Factory,
    r#"[
        event PairCreated(address indexed token0, address indexed token1, address pair, uint256 length)
    ]"#
);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPool {
    pub address: Address,
    pub token0: Address,
    pub token1: Address,
    pub fee: u32,
    pub block_number: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PoolRegistry {
    #[serde(default)]
    pub uniswap: HashMap<Address, DiscoveredPool>,
    #[serde(default)]
    pub pancake: HashMap<Address, DiscoveredPool>,
    #[serde(default)]
    pub sushiswap: HashMap<Address, DiscoveredPool>,
    #[serde(default)]
    pub camelot: HashMap<Address, DiscoveredPool>,
    pub last_scanned_block: u64,
}

impl PoolRegistry {
    pub fn new() -> Self {
        Self {
            uniswap: HashMap::new(),
            pancake: HashMap::new(),
            sushiswap: HashMap::new(),
            camelot: HashMap::new(),
            last_scanned_block: 0,
        }
    }

    pub fn total_pools(&self) -> usize {
        self.uniswap.len() + self.pancake.len() + self.sushiswap.len() + self.camelot.len()
    }
}

pub struct V3PoolDiscoverer {
    uniswap_factory: Address,
    pancake_factory: Address,
    sushiswap_factory: Address,
    camelot_factory: Address,
    provider: Arc<Provider<Ws>>,
}

impl V3PoolDiscoverer {
    pub fn new(provider: Arc<Provider<Ws>>) -> Self {
        info!("🛠️ Инициализация V3PoolDiscoverer...");
        let uniswap_factory = std::env::var("UNISWAP_V3_FACTORY")
            .expect("UNISWAP_V3_FACTORY not set")
            .parse()
            .unwrap();
        let pancake_factory = std::env::var("PANCAKESWAP_V3_FACTORY")
            .expect("PANCAKESWAP_V3_FACTORY not set")
            .parse()
            .unwrap();
        let sushiswap_factory = std::env::var("SUSHISWAP_V3_FACTORY")
            .expect("SUSHISWAP_V3_FACTORY not set")
            .parse()
            .unwrap();
        let camelot_factory = std::env::var("CAMELOT_V3_FACTORY")
            .expect("CAMELOT_V3_FACTORY not set")
            .parse()
            .unwrap();
        
        info!("🏭 Адреса фабрик:");
        info!("   Uniswap V3: {}", uniswap_factory);
        info!("   PancakeSwap V3: {}", pancake_factory);
        info!("   SushiSwap V3: {}", sushiswap_factory);
        info!("   Camelot V3: {}", camelot_factory);
        
        Self {
            uniswap_factory,
            pancake_factory,
            sushiswap_factory,
            camelot_factory,
            provider,
        }
    }

    // Последовательное сканирование Uniswap
    async fn scan_uniswap(
        &self,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        info!("🔵 UNISWAP: запуск сканирования блоков {}-{}", from_block, to_block);
        
        let total_blocks = to_block - from_block + 1;
        let batch_size = 100000;
        let mut all_pools = Vec::new();
        let mut current_block = from_block;
        let mut processed_blocks = 0;

        let factory = IUniswapV3Factory::new(self.uniswap_factory, self.provider.clone());

        while current_block <= to_block {
            let batch_end = std::cmp::min(current_block + batch_size - 1, to_block);

            match self.scan_uniswap_batch(&factory, current_block, batch_end).await {
                Ok(pools) => all_pools.extend(pools),
                Err(e) => warn!("⚠️ UNISWAP ошибка в {}-{}: {}", current_block, batch_end, e),
            }

            // Обновляем прогресс
            let blocks_processed = batch_end - current_block + 1;
            processed_blocks += blocks_processed;
            let progress = (processed_blocks as f64 / total_blocks as f64) * 100.0;
            
            info!("📊 UNISWAP: {:.2}% [{}/{} блоков] найдено пулов: {}", 
                  progress, processed_blocks, total_blocks, all_pools.len());

            // Переходим к следующему батчу
            current_block = batch_end + 1;

            // Небольшая пауза между батчами
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
        }

        info!("🎉 UNISWAP: сканирование завершено! Найдено {} пулов", all_pools.len());
        Ok(all_pools)
    }

    // Сканирование одного батча Uniswap
    async fn scan_uniswap_batch(
        &self,
        factory: &IUniswapV3Factory<Provider<Ws>>,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        match factory.pool_created_filter()
            .from_block(from_block)
            .to_block(BlockNumber::Number(to_block.into()))
            .query_with_meta()
            .await
        {
            Ok(events_with_meta) => {
                let mut pools = Vec::new();
                for (event, meta) in &events_with_meta {
                    pools.push(DiscoveredPool {
                        address: event.pool,
                        token0: event.token_0,
                        token1: event.token_1,
                        fee: event.fee,
                        block_number: meta.block_number.as_u64(),
                    });
                }
                debug!("✅ UNISWAP: {} пулов в {}-{}", pools.len(), from_block, to_block);
                Ok(pools)
            }
            Err(e) => {
                Err(Box::new(e) as Box<dyn std::error::Error>)
            }
        }
    }

    // Последовательное сканирование Pancake
    async fn scan_pancake(
        &self,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        info!("🟡 PANCAKE: запуск сканирования блоков {}-{}", from_block, to_block);
        
        let total_blocks = to_block - from_block + 1;
        let batch_size = 100500;
        let mut all_pools = Vec::new();
        let mut current_block = from_block;
        let mut processed_blocks = 0;

        let factory = IPancakeV3Factory::new(self.pancake_factory, self.provider.clone());

        while current_block <= to_block {
            let batch_end = std::cmp::min(current_block + batch_size - 1, to_block);

            match self.scan_pancake_batch(&factory, current_block, batch_end).await {
                Ok(pools) => all_pools.extend(pools),
                Err(e) => warn!("⚠️ PANCAKE ошибка в {}-{}: {}", current_block, batch_end, e),
            }

            // Обновляем прогресс
            let blocks_processed = batch_end - current_block + 1;
            processed_blocks += blocks_processed;
            let progress = (processed_blocks as f64 / total_blocks as f64) * 100.0;
            
            info!("📊 PANCAKE: {:.2}% [{}/{} блоков] найдено пулов: {}", 
                  progress, processed_blocks, total_blocks, all_pools.len());

            // Переходим к следующему батчу
            current_block = batch_end + 1;

            // Небольшая пауза между батчами
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
        }

        info!("🎉 PANCAKE: сканирование завершено! Найдено {} пулов", all_pools.len());
        Ok(all_pools)
    }

    // Сканирование одного батча Pancake
    async fn scan_pancake_batch(
        &self,
        factory: &IPancakeV3Factory<Provider<Ws>>,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        match factory.pool_created_filter()
            .from_block(from_block)
            .to_block(BlockNumber::Number(to_block.into()))
            .query_with_meta()
            .await
        {
            Ok(events_with_meta) => {
                let mut pools = Vec::new();
                for (event, meta) in &events_with_meta {
                    pools.push(DiscoveredPool {
                        address: event.pool,
                        token0: event.token_0,
                        token1: event.token_1,
                        fee: event.fee,
                        block_number: meta.block_number.as_u64(),
                    });
                }
                debug!("✅ PANCAKE: {} пулов в {}-{}", pools.len(), from_block, to_block);
                Ok(pools)
            }
            Err(e) => {
                Err(Box::new(e) as Box<dyn std::error::Error>)
            }
        }
    }

    // Последовательное сканирование SushiSwap
    async fn scan_sushi(
        &self,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        info!("🍣 SUSHI: запуск сканирования блоков {}-{}", from_block, to_block);
        
        let total_blocks = to_block - from_block + 1;
        let batch_size = 105000;
        let mut all_pools = Vec::new();
        let mut current_block = from_block;
        let mut processed_blocks = 0;

        let factory = ISushiSwapV3Factory::new(self.sushiswap_factory, self.provider.clone());

        while current_block <= to_block {
            let batch_end = std::cmp::min(current_block + batch_size - 1, to_block);

            match self.scan_sushi_batch(&factory, current_block, batch_end).await {
                Ok(pools) => all_pools.extend(pools),
                Err(e) => warn!("⚠️ SUSHI ошибка в {}-{}: {}", current_block, batch_end, e),
            }

            // Обновляем прогресс
            let blocks_processed = batch_end - current_block + 1;
            processed_blocks += blocks_processed;
            let progress = (processed_blocks as f64 / total_blocks as f64) * 100.0;
            
            info!("📊 SUSHI: {:.2}% [{}/{} блоков] найдено пулов: {}", 
                  progress, processed_blocks, total_blocks, all_pools.len());

            // Переходим к следующему батчу
            current_block = batch_end + 1;

            // Небольшая пауза между батчами
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
        }

        info!("🎉 SUSHI: сканирование завершено! Найдено {} пулов", all_pools.len());
        Ok(all_pools)
    }

    // Сканирование одного батча SushiSwap
    async fn scan_sushi_batch(
        &self,
        factory: &ISushiSwapV3Factory<Provider<Ws>>,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        match factory.pool_created_filter()
            .from_block(from_block)
            .to_block(BlockNumber::Number(to_block.into()))
            .query_with_meta()
            .await
        {
            Ok(events_with_meta) => {
                let mut pools = Vec::new();
                for (event, meta) in &events_with_meta {
                    pools.push(DiscoveredPool {
                        address: event.pool,
                        token0: event.token_0,
                        token1: event.token_1,
                        fee: event.fee,
                        block_number: meta.block_number.as_u64(),
                    });
                }
                debug!("✅ SUSHI: {} пулов в {}-{}", pools.len(), from_block, to_block);
                Ok(pools)
            }
            Err(e) => {
                Err(Box::new(e) as Box<dyn std::error::Error>)
            }
        }
    }

    // Последовательное сканирование Camelot
    async fn scan_camelot(
        &self,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        info!("🐪 CAMELOT: запуск сканирования блоков {}-{}", from_block, to_block);
        
        let total_blocks = to_block - from_block + 1;
        let batch_size = 105_000;
        let mut all_pools = Vec::new();
        let mut current_block = from_block;
        let mut processed_blocks = 0;

        let factory = ICamelotV3Factory::new(self.camelot_factory, self.provider.clone());

        while current_block <= to_block {
            let batch_end = std::cmp::min(current_block + batch_size - 1, to_block);

            match self.scan_camelot_batch(&factory, current_block, batch_end).await {
                Ok(pools) => all_pools.extend(pools),
                Err(e) => warn!("⚠️ CAMELOT ошибка в {}-{}: {}", current_block, batch_end, e),
            }

            // Обновляем прогресс
            let blocks_processed = batch_end - current_block + 1;
            processed_blocks += blocks_processed;
            let progress = (processed_blocks as f64 / total_blocks as f64) * 100.0;
            
            info!("📊 CAMELOT: {:.2}% [{}/{} блоков] найдено пулов: {}", 
                  progress, processed_blocks, total_blocks, all_pools.len());

            // Переходим к следующему батчу
            current_block = batch_end + 1;

            // Небольшая пауза между батчами
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
        }

        info!("🎉 CAMELOT: сканирование завершено! Найдено {} пулов", all_pools.len());
        Ok(all_pools)
    }

    // Сканирование одного батча Camelot
    async fn scan_camelot_batch(
        &self,
        factory: &ICamelotV3Factory<Provider<Ws>>,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<DiscoveredPool>, Box<dyn std::error::Error>> {
        match factory.pair_created_filter()
            .from_block(from_block)
            .to_block(BlockNumber::Number(to_block.into()))
            .query_with_meta()
            .await
        {
            Ok(events_with_meta) => {
                let mut pools = Vec::new();
                for (event, meta) in &events_with_meta {
                    pools.push(DiscoveredPool {
                        address: event.pair,
                        token0: event.token_0,
                        token1: event.token_1,
                        fee: 0,  // Временно 0, будет заполнено позже
                        block_number: meta.block_number.as_u64(),
                    });
                }
                debug!("✅ CAMELOT: {} пулов в {}-{}", pools.len(), from_block, to_block);
                Ok(pools)
            }
            Err(e) => {
                Err(Box::new(e) as Box<dyn std::error::Error>)
            }
        }
    }

    // ГЛАВНАЯ ФУНКЦИЯ: начать сканирование Uniswap
    pub async fn start_uniswap_discover(
        provider: Arc<Provider<Ws>>,
        start_block: u64,
        force_full_scan: bool,
    ) -> Result<PoolRegistry, Box<dyn std::error::Error>> {
        info!("🚀 ЗАПУСК СКАНИРОВАНИЯ UNISWAP ПУЛОВ");
        
        let discoverer = Self::new(provider);
        let mut registry = Self::load_registry_from_file("pools.json")?;

        // Если force_full_scan = true, сбрасываем last_scanned_block
        if force_full_scan {
            info!("🔄 ПРИНУДИТЕЛЬНОЕ ПОЛНОЕ СКАНИРОВАНИЕ UNISWAP");
            registry.last_scanned_block = 0;
        }

        // Получаем текущий блок
        let current_block = discoverer.provider.get_block_number().await?.as_u64();

        // Определяем с какого блока сканировать
        let scan_from_block = if registry.last_scanned_block == 0 {
            start_block
        } else {
            registry.last_scanned_block + 1
        };

        let pools = discoverer.scan_uniswap(scan_from_block, current_block).await?;
        
        for pool in pools {
            registry.uniswap.insert(pool.address, pool);
        }
        registry.last_scanned_block = current_block;

        Self::upsert_registry(&registry)?;
        info!("🎉 UNISWAP: завершено! Пулов: {}", registry.uniswap.len());
        
        Ok(registry)
    }

    // ГЛАВНАЯ ФУНКЦИЯ: начать сканирование PancakeSwap
    pub async fn start_pancake_discover(
        provider: Arc<Provider<Ws>>,
        start_block: u64,
        force_full_scan: bool,
    ) -> Result<PoolRegistry, Box<dyn std::error::Error>> {
        info!("🚀 ЗАПУСК СКАНИРОВАНИЯ PANCAKESWAP ПУЛОВ");
        
        let discoverer = Self::new(provider);
        let mut registry = Self::load_registry_from_file("pools.json")?;

        // Если force_full_scan = true, сбрасываем last_scanned_block
        if force_full_scan {
            info!("🔄 ПРИНУДИТЕЛЬНОЕ ПОЛНОЕ СКАНИРОВАНИЕ PANCAKE");
            registry.last_scanned_block = 0;
        }

        // Получаем текущий блок
        let current_block = discoverer.provider.get_block_number().await?.as_u64();

        // Определяем с какого блока сканировать
        let scan_from_block = if registry.last_scanned_block == 0 {
            start_block
        } else {
            registry.last_scanned_block + 1
        };

        let pools = discoverer.scan_pancake(scan_from_block, current_block).await?;
        
        for pool in pools {
            registry.pancake.insert(pool.address, pool);
        }
        registry.last_scanned_block = current_block;

        Self::upsert_registry(&registry)?;
        info!("🎉 PANCAKE: завершено! Пулов: {}", registry.pancake.len());
        
        Ok(registry)
    }

    // ГЛАВНАЯ ФУНКЦИЯ: начать сканирование SushiSwap
    pub async fn start_sushi_discover(
        provider: Arc<Provider<Ws>>,
        start_block: u64,
        force_full_scan: bool,
    ) -> Result<PoolRegistry, Box<dyn std::error::Error>> {
        info!("🚀 ЗАПУСК СКАНИРОВАНИЯ SUSHISWAP ПУЛОВ");
        
        let discoverer = Self::new(provider);
        let mut registry = Self::load_registry_from_file("pools.json")?;

        // Если force_full_scan = true, сбрасываем last_scanned_block
        if force_full_scan {
            info!("🔄 ПРИНУДИТЕЛЬНОЕ ПОЛНОЕ СКАНИРОВАНИЕ SUSHI");
            registry.last_scanned_block = 0;
        }

        // Получаем текущий блок
        let current_block = discoverer.provider.get_block_number().await?.as_u64();

        // Определяем с какого блока сканировать
        let scan_from_block = if registry.last_scanned_block == 0 {
            start_block
        } else {
            registry.last_scanned_block + 1
        };

        let pools = discoverer.scan_sushi(scan_from_block, current_block).await?;
        
        for pool in pools {
            registry.sushiswap.insert(pool.address, pool);
        }
        registry.last_scanned_block = current_block;

        Self::upsert_registry(&registry)?;
        info!("🎉 SUSHI: завершено! Пулов: {}", registry.sushiswap.len());
        
        Ok(registry)
    }

    // ГЛАВНАЯ ФУНКЦИЯ: начать сканирование Camelot
    pub async fn start_camelot_discover(
        provider: Arc<Provider<Ws>>,
        start_block: u64,
        force_full_scan: bool,
    ) -> Result<PoolRegistry, Box<dyn std::error::Error>> {
        info!("🚀 ЗАПУСК СКАНИРОВАНИЯ CAMELOT ПУЛОВ");
        
        let discoverer = Self::new(provider);
        let mut registry = Self::load_registry_from_file("pools.json")?;

        // Если force_full_scan = true, сбрасываем last_scanned_block
        if force_full_scan {
            info!("🔄 ПРИНУДИТЕЛЬНОЕ ПОЛНОЕ СКАНИРОВАНИЕ CAMELOT");
            registry.last_scanned_block = 0;
        }

        // Получаем текущий блок
        let current_block = discoverer.provider.get_block_number().await?.as_u64();

        // Определяем с какого блока сканировать
        let scan_from_block = if registry.last_scanned_block == 0 {
            start_block
        } else {
            registry.last_scanned_block + 1
        };

        let pools = discoverer.scan_camelot(scan_from_block, current_block).await?;
        
        for pool in pools {
            registry.camelot.insert(pool.address, pool);
        }
        registry.last_scanned_block = current_block;

        Self::upsert_registry(&registry)?;
        info!("🎉 CAMELOT: завершено! Пулов: {}", registry.camelot.len());
        
        Ok(registry)
    }

    

// Обновить registry (загружает старый, объединяет с новым, сохраняет)
fn upsert_registry(
    registry: &PoolRegistry,
) -> Result<(), Box<dyn std::error::Error>> {
    info!("💾 ОБНОВЛЕНИЕ РЕЕСТРА...");
    
    // Загружаем существующий реестр (если ошибка - используем пустой)
    let existing_registry = match Self::load_registry_from_file("pools.json") {
        Ok(reg) => reg,
        Err(e) => {
            warn!("⚠️ Не удалось загрузить реестр: {}, используем новый", e);
            PoolRegistry::new()
        }
    };
    
    // Объединяем данные
    let mut merged_registry = existing_registry;
    
    for (address, pool) in &registry.uniswap {
        merged_registry.uniswap.insert(*address, pool.clone());
    }
    
    for (address, pool) in &registry.pancake {
        merged_registry.pancake.insert(*address, pool.clone());
    }
    
    for (address, pool) in &registry.sushiswap {
        merged_registry.sushiswap.insert(*address, pool.clone());
    }
    
    for (address, pool) in &registry.camelot {
        merged_registry.camelot.insert(*address, pool.clone());
    }
    
    // Обновляем последний блок если нужно
    if registry.last_scanned_block > merged_registry.last_scanned_block {
        merged_registry.last_scanned_block = registry.last_scanned_block;
    }
    
    // Сохраняем объединенный реестр
    Self::save_registry_to_file(&merged_registry, "pools.json")?;
    
    info!("✅ Реестр обновлен. Всего пулов: {}", merged_registry.total_pools());
    Ok(())
}


    // Сохранить registry в JSON
    fn save_registry_to_file(
        registry: &PoolRegistry,
        filename: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let json = serde_json::to_string_pretty(registry)?;
        fs::write(filename, json)?;
        Ok(())
    }

    

    // Загрузить registry из JSON
    fn load_registry_from_file(
        filename: &str,
    ) -> Result<PoolRegistry, Box<dyn std::error::Error>> {
        if !std::path::Path::new(filename).exists() {
            info!("📂 Файл {} не найден, создаем новый реестр", filename);
            return Ok(PoolRegistry::new());
        }
    
        let content = fs::read_to_string(filename)?;
        
        // Пробуем десериализовать
        match serde_json::from_str(&content) {
            Ok(registry) => {
                info!("✅ Реестр загружен из {}", filename);
                Ok(registry)
            }
            Err(e) => {
                warn!("⚠️ Ошибка загрузки реестра: {}", e);
                
                // Сохраняем поврежденный файл как backup
                let backup_filename = "pools_restore.json";
                fs::copy(filename, backup_filename)?;
                info!("📂 Создан backup поврежденного файла: {}", backup_filename);
                
                // Создаем новый реестр в памяти
                info!("🆕 Создаем новый реестр в памяти");
                Ok(PoolRegistry::new())
            }
        }
    }
}