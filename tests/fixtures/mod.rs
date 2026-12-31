use tinypg::StartupConfig;

pub fn startup_config() -> StartupConfig {
    StartupConfig {
        user: "fixture_user".into(),
        database: "fixture_db".into(),
        password: None,
        application_name: None,
    }
}

pub fn fixture_port() -> u16 {
    std::env::var("TINYPG_TEST_PORT")
        .expect("TINYPG_TEST_PORT is required")
        .parse()
        .unwrap()
}
