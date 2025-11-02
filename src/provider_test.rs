use ethers_providers::{Http, Middleware, Provider, Ws};
use tracing::{info, warn};

/// Тестирование HTTP-провайдера
pub async fn test_provider_http(name: &str, url: &str) {
    info!("🔌 Тестируем {}:", name);

    let provider_result = Provider::<Http>::try_from(url);
    match provider_result {
        Ok(provider) => {
            match provider.get_block_number().await {
                Ok(block) => info!("   ✅ HTTP: блок {}", block),
                Err(e) => warn!("   ❌ HTTP ошибка: {}", e),
            }
        }
        Err(e) => {
            warn!("   ❌ Не удалось создать HTTP провайдер: {}", e);
        }
    }
}

/// Тестирование WS-провайдера
pub async fn test_provider_ws(name: &str, url: &str) {
    info!("🔌 Тестируем {}:", name);
    match Ws::connect(url).await {
        Ok(ws) => {
            let provider = Provider::new(ws);
            match provider.get_block_number().await {
                Ok(block) => info!("   ✅ WS: блок {}", block),
                Err(e) => warn!("   ❌ WS ошибка: {}", e),
            }
        }
        Err(e) => {
            warn!("   ❌ Не удалось создать WS провайдер: {}", e);
        }
    }
}

/// Тестирование всех провайдеров
pub async fn test_all_providers() {
    info!("📦 ТЕСТИРОВАНИЕ ВСЕХ ПРОВАЙДЕРОВ...");

    // Провайдер 1: Infura First
    if let (Ok(ws_url), Ok(http_url)) = (
        std::env::var("WS_PROVIDER_ARBITRUM_INFURA_FIRST"),
        std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_FIRST"),
    ) {
        test_provider_ws("Infura First WS", &ws_url).await;
        test_provider_http("Infura First HTTP", &http_url).await;
    } else {
        warn!("⚠️ Infura First: переменные окружения не найдены");
    }

    // Провайдер 2: Infura Second
    if let (Ok(ws_url), Ok(http_url)) = (
        std::env::var("WS_PROVIDER_ARBITRUM_INFURA_SECOND"),
        std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_SECOND"),
    ) {
        test_provider_ws("Infura Second WS", &ws_url).await;
        test_provider_http("Infura Second HTTP", &http_url).await;
    } else {
        warn!("⚠️ Infura Second: переменные окружения не найдены");
    }

    // Провайдер 3: Alchemy First
    if let (Ok(ws_url), Ok(http_url)) = (
        std::env::var("WS_PROVIDER_ARBITRUM_ALCHEMY_FIRST"),
        std::env::var("HTTP_PROVIDER_ARBITRUM_ALCHEMY_FIRST"),
    ) {
        test_provider_ws("Alchemy First WS", &ws_url).await;
        test_provider_http("Alchemy First HTTP", &http_url).await;
    } else {
        warn!("⚠️ Alchemy First: переменные окружения не найдены");
    }

    // Провайдер 4: Infura Third
    if let (Ok(ws_url), Ok(http_url)) = (
        std::env::var("WS_PROVIDER_ARBITRUM_INFURA_THIRD"),
        std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_THIRD"),
    ) {
        test_provider_ws("Infura Third WS", &ws_url).await;
        test_provider_http("Infura Third HTTP", &http_url).await;
    } else {
        warn!("⚠️ Infura Third: переменные окружения не найдены");
    }

    info!("🎯 ТЕСТИРОВАНИЕ ЗАВЕРШЕНО");
    
}


/*
 //-----------------------------------------------------------------  прямое подключение к провайдерам
 info!("🚀 Прямое подключение к провайдерам...");

 // Функция для тестирования провайдера
 async fn test_provider_http(name: &str, url: &str) {
     info!("🔌 Тестируем {}:", name);
     
     // Создаем HTTP провайдер
     let provider_result = Provider::<Http>::try_from(url);
     
     match provider_result {
         Ok(provider) => {
             match provider.get_block_number().await {
                 Ok(block) => info!("   ✅ HTTP: блок {}", block),
                 Err(e) => warn!("   ❌ HTTP ошибка: {}", e),
             }
         }
         Err(e) => {
             warn!("   ❌ Не удалось создать HTTP провайдер: {}", e);
         }
     }
 }

 async fn test_provider_ws(name: &str, url: &str) {
     info!("🔌 Тестируем {}:", name);
     match Ws::connect(url).await {
         Ok(ws) => {
             let provider = Provider::new(ws);
             match provider.get_block_number().await {
                 Ok(block) => info!("   ✅ WS: блок {}", block),
                 Err(e) => warn!("   ❌ WS ошибка: {}", e),
             }
         }
         Err(e) => {
             warn!("   ❌ Не удалось создать WS провайдер: {}", e);
         }
     }
 }

 // Тестируем все провайдеры
 info!("📦 ТЕСТИРОВАНИЕ ВСЕХ ПРОВАЙДЕРОВ...");

 
 // Провайдер 1: Infura First
 if let (Ok(ws_url), Ok(http_url)) = (
     std::env::var("WS_PROVIDER_ARBITRUM_INFURA_FIRST"),
     std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_FIRST")
 ) {
     test_provider_ws("Infura First WS", &ws_url).await;
     test_provider_http("Infura First HTTP", &http_url).await;
     } else {
         warn!("⚠️ Infura First: переменные окружения не найдены");
 }

 // Провайдер 2: Infura Second
 if let (Ok(ws_url), Ok(http_url)) = (
     std::env::var("WS_PROVIDER_ARBITRUM_INFURA_SECOND"),
     std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_SECOND")
 ) {
     test_provider_ws("Infura Second WS", &ws_url).await;
     test_provider_http("Infura Second HTTP", &http_url).await;
 } else {
     warn!("⚠️ Infura Second: переменные окружения не найдены");
 }

 // Провайдер 3: Alchemy First
 if let (Ok(ws_url), Ok(http_url)) = (
     std::env::var("WS_PROVIDER_ARBITRUM_ALCHEMY_FIRST"),
     std::env::var("HTTP_PROVIDER_ARBITRUM_ALCHEMY_FIRST")
 ) {
     test_provider_ws("Alchemy First WS", &ws_url).await;
     test_provider_http("Alchemy First HTTP", &http_url).await;
 } else {
     warn!("⚠️ Alchemy First: переменные окружения не найдены");
 }

 // Провайдер 4: Infura Third
 if let (Ok(ws_url), Ok(http_url)) = (
     std::env::var("WS_PROVIDER_ARBITRUM_INFURA_THIRD"),
     std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_THIRD")
 ) {
     test_provider_ws("Infura Third WS", &ws_url).await;
     test_provider_http("Infura Third HTTP", &http_url).await;
 } else {
     warn!("⚠️ Infura Third: переменные окружения не найдены");
 }

 info!("🎯 ТЕСТИРОВАНИЕ ЗАВЕРШЕНО");
*/

