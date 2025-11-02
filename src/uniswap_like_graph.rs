use dashmap::DashMap;
use tracing::info;
use std::hash::RandomState;
use ethers::types::{Address, U256, U128};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;

// Основная структура графа
#[derive(Clone, Debug)]
pub struct UniversalGraph {
    // УЗЛЫ: АдресПула -> (Токен1, Токен2, DexType)
    pub nodes: DashMap<Address, (Address, Address, DexType), RandomState>,
    
    // РЕБРА: (Токен1, Токен2) -> [Список пулов на разных DEX]
    pub edges: DashMap<(Address, Address), Vec<(DexType, Address)>, RandomState>,
    
    // ДАННЫЕ ДЛЯ АРБИТРАЖА: АдресПула -> UniswapLikePool
    pub pool_data: DashMap<Address, UniswapLikePool, RandomState>,
}

// Снапшот для сериализации
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniversalGraphSnapshot {
    pub nodes: HashMap<Address, (Address, Address, DexType)>,
    pub edges: HashMap<(Address, Address), Vec<(DexType, Address)>>,
    pub pool_data: HashMap<Address, UniswapLikePool>,
}

// Типы бирж
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum DexType {
    Uniswap,
    Pancake, 
    Sushi,
    Camelot,
}

// Данные пула для арбитража
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniswapLikePool {
    pub pool_address: Address,
    pub pool_dex_type: DexType,
    pub token_a_address: Address,
    pub token_b_address: Address,
    pub token_a_liquidity: U256,
    pub token_b_liquidity: U256,
    pub token_a_decimals: u8,
    pub token_b_decimals: u8,
    pub token_a_symbol: String,
    pub token_b_symbol: String,    
    pub sqrt_price_x96_ab: U256,
    pub sqrt_price_x96_ba: U256,    
    pub liquidity: U128,
    pub tick: i32,    
    pub fee_bps: u32,
    pub block_number: u64,
}

impl UniversalGraph {
    // СОЗДАНИЕ НОВОГО ГРАФА
    pub fn new() -> Self {
        Self {
            nodes: DashMap::with_capacity_and_hasher_and_shard_amount(2000, RandomState::new(), 32),
            edges: DashMap::with_capacity_and_hasher_and_shard_amount(1000, RandomState::new(), 16),
            pool_data: DashMap::with_capacity_and_hasher_and_shard_amount(2000, RandomState::new(), 32),
        }
    }

    // ДОБАВЛЕНИЕ ПОЛНОГО ПУЛА В ГРАФ
    pub fn add_pool(&self, pool: UniswapLikePool, dex: DexType) {
        let pool_address = pool.pool_address;
        let token_a = pool.token_a_address;
        let token_b = pool.token_b_address;

        // Добавляем в nodes
        self.nodes.insert(pool_address, (token_a, token_b, dex.clone()));
        
        // Добавляем в edges
        let token_pair = Self::normalize_token_pair(token_a, token_b);
        self.edges
            .entry(token_pair)
            .or_insert_with(Vec::new)
            .push((dex, pool_address));
            
        // Добавляем полные данные пула
        self.pool_data.insert(pool_address, pool);
    }

    // ОБНОВЛЕНИЕ ДАННЫХ ПУЛА
    pub fn update_pool(&self, pool: UniswapLikePool) -> bool {
        let pool_address = pool.pool_address;
        
        if let Some(mut existing_pool) = self.pool_data.get_mut(&pool_address) {
            *existing_pool = pool;
            true
        } else {
            false
        }
    }

    // ОБНОВЛЕНИЕ ЛИКВИДНОСТИ И ЦЕН ПУЛА
    pub fn update_pool_liquidity(
        &self,
        pool_address: Address,
        token_a_liquidity: U256,
        token_b_liquidity: U256,
        sqrt_price_x96_ab: U256,
        sqrt_price_x96_ba: U256,
        liquidity: U128,
        tick: i32,
        block_number: u64,
    ) -> bool {
        if let Some(mut pool) = self.pool_data.get_mut(&pool_address) {
            pool.token_a_liquidity = token_a_liquidity;
            pool.token_b_liquidity = token_b_liquidity;
            pool.sqrt_price_x96_ab = sqrt_price_x96_ab;
            pool.sqrt_price_x96_ba = sqrt_price_x96_ba;
            pool.liquidity = liquidity;
            pool.tick = tick;
            pool.block_number = block_number;
            true
        } else {
            false
        }
    }

    // ПОЛУЧЕНИЕ ДАННЫХ ПУЛА ПО АДРЕСУ
    pub fn get_pool(&self, pool_address: Address) -> Option<UniswapLikePool> {
        self.pool_data.get(&pool_address).map(|p| p.clone())
    }

    // ПОИСК ВСЕХ ПУЛОВ ДЛЯ ПАРЫ ТОКЕНОВ
    pub fn get_pools_for_tokens(
        &self,
        token_a: Address,
        token_b: Address,
    ) -> Option<Vec<UniswapLikePool>> {
        let token_pair = Self::normalize_token_pair(token_a, token_b);
        
        self.edges.get(&token_pair).map(|pools| {
            pools.iter()
                .filter_map(|(_, pool_addr)| {
                    self.pool_data.get(pool_addr).map(|p| p.clone())
                })
                .collect()
        })
    }

    // ПОИСК ПУЛОВ ПО DEX ДЛЯ ПАРЫ ТОКЕНОВ
    pub fn get_pools_for_tokens_by_dex(
        &self,
        token_a: Address,
        token_b: Address,
        dex: DexType,
    ) -> Vec<UniswapLikePool> {
        let token_pair = Self::normalize_token_pair(token_a, token_b);
        
        if let Some(pools) = self.edges.get(&token_pair) {
            pools.iter()
                .filter_map(|(pool_dex, pool_addr)| {
                    if *pool_dex == dex {
                        self.pool_data.get(pool_addr).map(|p| p.clone())
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            Vec::new()
        }
    }

// В методе get_all_pools_by_dex
pub fn get_all_pools_by_dex(&self, dex: DexType) -> Vec<UniswapLikePool> {
    self.pool_data
        .iter()
        .filter_map(|entry| {
            let pool_addr = *entry.key();
            let pool_data = entry.value();
            
            // Исправлено: правильное извлечение данных из DashMap
            if let Some(node) = self.nodes.get(&pool_addr) {
                let (_, _, pool_dex) = node.value();
                if *pool_dex == dex {
                    return Some(pool_data.clone());
                }
            }
            None
        })
        .collect()
}

// В методе remove_pool
pub fn remove_pool(&self, pool_address: Address) -> bool {
    // Удаляем из pool_data
    if self.pool_data.remove(&pool_address).is_some() {
        // Удаляем из nodes
        if let Some((_, node_data)) = self.nodes.remove(&pool_address) {
            let (token_a, token_b, _) = node_data;
            
            // Удаляем из edges
            let token_pair = Self::normalize_token_pair(token_a, token_b);
            if let Some(mut pools) = self.edges.get_mut(&token_pair) {
                pools.retain(|(_, addr)| *addr != pool_address);
                
                // Если список пуст, удаляем всю запись
                if pools.is_empty() {
                    drop(pools); // Явно освобождаем mutable ссылку
                    self.edges.remove(&token_pair);
                }
            }
        }
        true
    } else {
        false
    }
}

    // НОРМАЛИЗАЦИЯ ПАРЫ ТОКЕНОВ
    fn normalize_token_pair(a: Address, b: Address) -> (Address, Address) {
        if a < b { (a, b) } else { (b, a) }
    }

    // СОХРАНЕНИЕ ГРАФА В ФАЙЛ
    pub fn save_to_file(&self, filename: &str) -> Result<(), Box<dyn std::error::Error>> {
        let snapshot = self.create_snapshot();
        let json = serde_json::to_string_pretty(&snapshot)?;
        fs::write(filename, json)?;
        info!("💾 Graph saved to: {}", filename);
        Ok(())
    }

    // ЗАГРУЗКА ГРАФА ИЗ ФАЙЛА
    pub fn load_from_file(filename: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(filename)?;
        let snapshot: UniversalGraphSnapshot = serde_json::from_str(&content)?;
        info!("📂 Graph loaded from: {}", filename);
        Ok(Self::from_snapshot(snapshot))
    }

    // СОЗДАНИЕ СНАПШОТА ДЛЯ СЕРИАЛИЗАЦИИ
    pub fn create_snapshot(&self) -> UniversalGraphSnapshot {
        UniversalGraphSnapshot {
            nodes: self.nodes
                .iter()
                .map(|entry| (*entry.key(), entry.value().clone()))
                .collect(),
            edges: self.edges
                .iter()
                .map(|entry| (entry.key().clone(), entry.value().clone()))
                .collect(),
            pool_data: self.pool_data
                .iter()
                .map(|entry| (*entry.key(), entry.value().clone()))
                .collect(),
        }
    }

    // ВОССТАНОВЛЕНИЕ ИЗ СНАПШОТА
    pub fn from_snapshot(snapshot: UniversalGraphSnapshot) -> Self {
        let graph = Self::new();
        
        for (addr, (token_a, token_b, dex)) in snapshot.nodes {
            graph.nodes.insert(addr, (token_a, token_b, dex));
        }
        
        for (token_pair, pools) in snapshot.edges {
            graph.edges.insert(token_pair, pools);
        }
        
        for (addr, data) in snapshot.pool_data {
            graph.pool_data.insert(addr, data);
        }
        
        graph
    }

    // СТАТИСТИКА ГРАФА
    pub fn get_stats(&self) -> GraphStats {
        GraphStats {
            total_pools: self.nodes.len(),
            total_token_pairs: self.edges.len(),
            dex_distribution: self.get_dex_distribution(),
        }
    }

    // РАСПРЕДЕЛЕНИЕ ПО DEX
    fn get_dex_distribution(&self) -> HashMap<DexType, usize> {
        let mut distribution = HashMap::new();
        
        for entry in self.nodes.iter() {
            let (_, _, dex) = entry.value();
            *distribution.entry(dex.clone()).or_insert(0) += 1;
        }
        
        distribution
    }

    

}

// СТАТИСТИКА ГРАФА
#[derive(Clone, Debug)]
pub struct GraphStats {
    pub total_pools: usize,
    pub total_token_pairs: usize,
    pub dex_distribution: HashMap<DexType, usize>,
}

// АРБИТРАЖНАЯ ВОЗМОЖНОСТЬ
#[derive(Clone, Debug)]
pub struct ArbitrageOpportunity {
    pub token_a: Address,
    pub token_b: Address,
    pub buy_dex: DexType,
    pub sell_dex: DexType,
    pub buy_pool: Address,
    pub sell_pool: Address,
    pub profit: i64,
}

// МЕТОДЫ ДЛЯ ЛОГИРОВАНИЯ
impl UniswapLikePool {
    pub fn get_pool_description(&self) -> String {
        format!(
            "{}/{} (fee: {}bps)",
            self.token_a_symbol, self.token_b_symbol, self.fee_bps
        )
    }

    pub fn get_price_info(&self) -> String {
        format!(
            "{} -> {}: {:?}",
            self.token_a_symbol, self.token_b_symbol, self.sqrt_price_x96_ab
        )
    }

    pub fn get_effective_price(&self) -> U256 {
        // Заглушка для расчета эффективной цены
        self.sqrt_price_x96_ab
    }
}

impl GraphStats {
    pub fn print_stats(&self) {
        println!("📊 Graph Statistics:");
        println!("   Total pools: {}", self.total_pools);
        println!("   Total token pairs: {}", self.total_token_pairs);
        println!("   DEX distribution:");
        for (dex, count) in &self.dex_distribution {
            println!("     {:?}: {}", dex, count);
        }
    }
}

impl std::fmt::Display for DexType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DexType::Uniswap => write!(f, "Uniswap"),
            DexType::Pancake => write!(f, "PancakeSwap"),
            DexType::Sushi => write!(f, "SushiSwap"),
            DexType::Camelot => write!(f, "Camelot"),
        }
    }
}