use ethers::prelude::*;
use ethers_providers::{Ws, Http};
use governor::{Quota, RateLimiter};
use std::num::NonZeroU32;
use std::sync::Arc;
use governor::clock::DefaultClock;
use governor::state::InMemoryState;
use governor::state::NotKeyed;
use tracing::{info, warn};

#[allow(dead_code)]
pub struct ProviderManager {
    pub connection_1_ws: Option<Arc<Provider<Ws>>>,
    pub connection_1_http: Option<Arc<Provider<Http>>>,
    pub connection_2_ws: Option<Arc<Provider<Ws>>>,
    pub connection_2_http: Option<Arc<Provider<Http>>>,
    pub connection_3_ws: Option<Arc<Provider<Ws>>>,
    pub connection_3_http: Option<Arc<Provider<Http>>>,
    pub connection_4_ws: Option<Arc<Provider<Ws>>>,
    pub connection_4_http: Option<Arc<Provider<Http>>>,
    limiter_500: Arc<RateLimiter<NotKeyed, InMemoryState, DefaultClock>>,
}

#[allow(dead_code)]
impl ProviderManager {
    pub async fn new() -> Result<Arc<Self>, Box<dyn std::error::Error>> {
        // Создаем лимитер
        let rps_limit_500 = NonZeroU32::new(500).unwrap();
        let quota = Quota::per_second(rps_limit_500);
        let limiter_500 = Arc::new(RateLimiter::direct(quota));

        info!("🔄 Инициализация провайдеров...");

        // Функция для безопасного создания подключения
        async fn create_ws(url: &str, name: &str) -> Option<Arc<Provider<Ws>>> {
            match Ws::connect(url).await {
                Ok(ws) => {
                    info!("✅ {} WebSocket подключен", name);
                    Some(Arc::new(Provider::new(ws)))
                }
                Err(e) => {
                    warn!("❌ {} WebSocket ошибка: {}", name, e);
                    None
                }
            }
        }

        async fn create_http(url: &str, name: &str) -> Option<Arc<Provider<Http>>> {
            match Provider::<Http>::try_from(url) {
                Ok(provider) => {
                    info!("✅ {} HTTP подключен", name);
                    Some(Arc::new(provider))
                }
                Err(e) => {
                    warn!("❌ {} HTTP ошибка: {}", name, e);
                    None
                }
            }
        }

        // Connection 1: Infura First
        let infura_first_ws_url = std::env::var("WS_PROVIDER_ARBITRUM_INFURA_FIRST").ok();
        let infura_first_http_url = std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_FIRST").ok();
        
        let connection_1_ws = if let Some(url) = &infura_first_ws_url {
            create_ws(url, "Infura First WS").await
        } else {
            None
        };
        
        let connection_1_http = if let Some(url) = &infura_first_http_url {
            create_http(url, "Infura First HTTP").await
        } else {
            None
        };

        // Connection 2: Infura Second
        let infura_second_ws_url = std::env::var("WS_PROVIDER_ARBITRUM_INFURA_SECOND").ok();
        let infura_second_http_url = std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_SECOND").ok();
        
        let connection_2_ws = if let Some(url) = &infura_second_ws_url {
            create_ws(url, "Infura Second WS").await
        } else {
            None
        };
        
        let connection_2_http = if let Some(url) = &infura_second_http_url {
            create_http(url, "Infura Second HTTP").await
        } else {
            None
        };

        // Connection 3: Alchemy First
        let alchemy_first_ws_url = std::env::var("WS_PROVIDER_ARBITRUM_ALCHEMY_FIRST").ok();
        let alchemy_first_http_url = std::env::var("HTTP_PROVIDER_ARBITRUM_ALCHEMY_FIRST").ok();
        
        let connection_3_ws = if let Some(url) = &alchemy_first_ws_url {
            create_ws(url, "Alchemy First WS").await
        } else {
            None
        };
        
        let connection_3_http = if let Some(url) = &alchemy_first_http_url {
            create_http(url, "Alchemy First HTTP").await
        } else {
            None
        };

        // Connection 4: Infura Third
        let infura_third_ws_url = std::env::var("WS_PROVIDER_ARBITRUM_INFURA_THIRD").ok();
        let infura_third_http_url = std::env::var("HTTP_PROVIDER_ARBITRUM_INFURA_THIRD").ok();
        
        let connection_4_ws = if let Some(url) = &infura_third_ws_url {
            create_ws(url, "Infura Third WS").await
        } else {
            None
        };
        
        let connection_4_http = if let Some(url) = &infura_third_http_url {
            create_http(url, "Infura Third HTTP").await
        } else {
            None
        };

        // Проверяем что хотя бы один провайдер работает (раздельно для WS и HTTP)
        let working_ws_providers = [
            &connection_1_ws,
            &connection_2_ws,
            &connection_3_ws,
            &connection_4_ws,
        ].iter().filter(|p| p.is_some()).count();

        let working_http_providers = [
            &connection_1_http,
            &connection_2_http,
            &connection_3_http,
            &connection_4_http,
        ].iter().filter(|p| p.is_some()).count();

        if working_ws_providers == 0 {
            warn!("⚠️ Ни один WS провайдер не подключен!");
        } else {
            info!("✅ Рабочих WS провайдеров: {}", working_ws_providers);
        }

        if working_http_providers == 0 {
            warn!("⚠️ Ни один HTTP провайдер не подключен!");
        } else {
            info!("✅ Рабочих HTTP провайдеров: {}", working_http_providers);
        }

        Ok(Arc::new(Self {
            connection_1_ws,
            connection_1_http,
            connection_2_ws,
            connection_2_http,
            connection_3_ws,
            connection_3_http,
            connection_4_ws,
            connection_4_http,
            limiter_500,
        }))
    }

    // Общий метод rate limiting для всех провайдеров
    pub async fn with_rate_limit_500(&self) {
        self.limiter_500.until_ready().await;
    }

    // Вспомогательные методы для получения рабочего провайдера
    pub fn get_first_working_ws(&self) -> Option<Arc<Provider<Ws>>> {
        self.connection_3_ws.as_ref()  // Alchemy First
            .or_else(|| self.connection_4_ws.as_ref())  // Infura Third
            .or_else(|| self.connection_1_ws.as_ref())
            .or_else(|| self.connection_2_ws.as_ref())
            .cloned()
    }

    pub fn get_first_working_http(&self) -> Option<Arc<Provider<Http>>> {
        self.connection_3_http.as_ref()  // Alchemy First
            .or_else(|| self.connection_4_http.as_ref())  // Infura Third
            .or_else(|| self.connection_1_http.as_ref())
            .or_else(|| self.connection_2_http.as_ref())
            .cloned()
    }
}