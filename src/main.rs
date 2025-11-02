use std::fs::create_dir_all;

use tracing::{debug,info};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{fmt, EnvFilter, prelude::*};
use tracing_appender::non_blocking::{NonBlocking};
use tracing_appender::non_blocking::WorkerGuard as NonBlockingWorkerGuard;


mod provider;
//mod v3_pool_discover;
mod uniswap_like_graph;
//mod v4_pool_discover;
mod provider_test;
//mod token;
//mod token_white_list;

#[tokio::main]

async fn main() -> Result<(), Box<dyn std::error::Error>> {
    
    
    //----------------------------------------------------------------- инициализировали логгера в файл и консоль
    // Создаем директорию для логов если её нет
    create_dir_all("./logs")?;
   
    
    // Создаем кастомный appender с сохранением расширения
    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::MINUTELY)
        .filename_prefix("bot_log")
        .filename_suffix("txt")
        .build("./logs")
        .expect("failed to create log file");
    
    let (non_blocking, _guard): (NonBlocking, NonBlockingWorkerGuard) = tracing_appender::non_blocking(file_appender);

    // Фильтр для уровней логирования - DEBUG и выше  
    let filter = EnvFilter::new("info");

    // Слой для записи в файл
    let file_layer = fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true)
        .with_line_number(true)
        .with_thread_names(false)
        .with_filter(filter.clone()); // Применяем фильтр

    // Слой для вывода в терминал
    let stdout_layer = fmt::layer()
        .with_writer(std::io::stdout)
        .with_ansi(true)
        .with_target(true)
        .with_line_number(true)
        .with_thread_names(false)
        .with_filter(filter); // Применяем тот же фильтр

    // Инициализация логгера с обоими слоями
    tracing_subscriber::registry()
        .with(file_layer)
        .with(stdout_layer)
        .init();

    // Логирование инициализации логгера
    info!("[MAIN] Логгер инициализирован");
    debug!("Уровень логирования: DEBUG и выше");
    
    
    //-----------------------------------------------------------------  инициализировали env
    dotenv::dotenv().ok();
      
    
//-----------------------------------------------------------------  инициализировали провайдера

info!("🚀 Инициализация ProviderManager...");
let provider_manager = provider::ProviderManager::new().await?;

    //----------------------------------------------------------------- Тестирование провайдеров

    
    info!("📦 ЗАПУСК ТЕСТИРОВАНИЯ ПРОВАЙДЕРОВ...");
    provider_test::test_all_providers().await;
/* //------------------------------------------------------------------------------------------- сканирование пулов v3

//-----------------------------------------------------------------------сванрование Camelot v3


info!("🐪 ШАГ 4: ЗАПУСК СКАНИРОВАНИЯ CAMELOT");
let camelot_provider = provider_manager.connection_4_ws
    .as_ref()
    .expect("❌ Провайдер 4 (Infura Third WS) недоступен")
    .clone();

let start_camelot_block = std::env::var("CAMELOT_START_BLOCK")
    .unwrap_or_else(|_| "35061163".to_string())
    .parse()
    .expect("❌ Неверный формат CAMELOT_START_BLOCK");

let _final_registry = v3_pool_discover::V3PoolDiscoverer::start_camelot_discover(
    camelot_provider,
    start_camelot_block, // Стартовый блок из env
    true,
).await?;

info!("🎉 CAMELOT СКАНИРОВАНИЕ ЗАВЕРШЕНО");


//----------------------------------------------------------------- сканирование пулов v3 для SushiSwap
info!("🍣 ШАГ 3: ЗАПУСК СКАНИРОВАНИЯ SUSHISWAP");
let sushi_provider = provider_manager.connection_4_ws
    .as_ref()
    .expect("❌ Провайдер 4 (Infura Third WS) недоступен")
    .clone();

let start_sushi_block = std::env::var("START_SUSHISWAP_BLOCK")
    .unwrap_or_else(|_| "75998697".to_string())
    .parse()
    .expect("❌ Неверный формат START_SUSHISWAP_BLOCK");

let _final_registry = v3_pool_discover::V3PoolDiscoverer::start_sushi_discover(
    sushi_provider,
    start_sushi_block, // Стартовый блок из env
    true,
).await?;

info!("🎉 SUSHISWAP СКАНИРОВАНИЕ ЗАВЕРШЕНО");


      // ШАГ 1: Сканирование Uniswap
info!("🔵 ШАГ 1: ЗАПУСК СКАНИРОВАНИЯ UNISWAP");
let uniswap_provider = provider_manager.get_first_working_ws()
.expect("❌ Не найден рабочий WS провайдер для Uniswap");


    let _registry_after_uniswap = v3_pool_discover::V3PoolDiscoverer::start_uniswap_discover(
    uniswap_provider,
    12369621, // Стартовый блок
    true,
).await?;

info!("⏳ UNISWAP СКАНИРОВАНИЕ ЗАВЕРШЕНО, ПЕРЕХОДИМ К PANCAKE");
       
// ШАГ 2: Сканирование PancakeSwap
info!("🟡 ШАГ 2: ЗАПУСК СКАНИРОВАНИЯ PANCAKESWAP");
// Используем другой провайдер для Pancake (например, connection_4_ws)
let pancake_provider = provider_manager.connection_4_ws
    .as_ref()
    .expect("❌ Провайдер 4 (Infura Third WS) недоступен")
    .clone();

let _final_registry = v3_pool_discover::V3PoolDiscoverer::start_pancake_discover(
    pancake_provider,
    12369621, // Стартовый блок
    true,
).await?;
     
 */
//----------------------------------------------------------------- сканирование пулов v4
/*
info!("🔷 ЗАПУСК СКАНИРОВАНИЯ UNISWAP V4");
let v4_provider = provider_manager.connection_1_ws
    .as_ref()
    .expect("❌ Провайдер недоступен")
    .clone();

let v4_registry = v4_pool_discover::V4PoolDiscoverer::start_uniswap_v4_discover(
    v4_provider,
    197_808_744, // Более поздний стартовый блок для тестирования
    true,
).await?;

info!("🎯 UNISWAP V4 СКАНИРОВАНИЕ ЗАВЕРШЕНО");
info!("📊 V4 пулов найдено: {}", v4_registry.uniswap_v4.len());

// Вывод первых нескольких пулов для проверки
for (i, (pool_id, pool)) in v4_registry.uniswap_v4.iter().take(5).enumerate() {
    info!("🏊 Пул {}: ID={}", i + 1, pool_id);
    info!("   Currency0: {}, Currency1: {}", pool.currency0, pool.currency1);
    info!("   Fee: {}, TickSpacing: {}", pool.fee, pool.tick_spacing);
    info!("   Hooks: {}, Block: {}", pool.hooks, pool.block_number);
}
*/
    
    Ok(())
}