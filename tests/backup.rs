//! Backup, restauração e dados de demonstração, em arquivos reais.

mod comum;

use std::fs;
use std::path::Path;

use chrono::{Datelike, Days, Weekday};
use comum::{ambiente, cliente, insumo, kg, recusado};
use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::config::Pastas;
use pizzaria_gestor::domain::backup::nome_automatico;
use pizzaria_gestor::domain::dinheiro::Dinheiro;
use pizzaria_gestor::domain::quantidade::Quantidade;
use pizzaria_gestor::erro::ErroApp;
use rusqlite::Connection;

fn arquivos(pasta: &Path) -> Vec<String> {
    let mut nomes: Vec<String> =
        fs::read_dir(pasta).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    nomes.sort();
    nomes
}

fn nomes(app: &Aplicacao) -> Vec<String> {
    app.clientes().unwrap().into_iter().map(|c| c.nome).collect()
}

#[test]
fn backup_manual_volta_com_os_dados_e_guarda_os_atuais() {
    let mut a = ambiente();
    a.app.salvar_cliente(&cliente("Ana", "11911111111")).unwrap();
    let pendrive = a.pastas.dados.join("Pendrive do João");
    fs::create_dir(&pendrive).unwrap();
    let arquivo = a.app.fazer_backup(&pendrive).unwrap();
    assert_eq!(arquivos(&pendrive).len(), 1, "não deve sobrar arquivo parcial");

    a.app.salvar_cliente(&cliente("Bia", "11922222222")).unwrap();
    // Copiado de um CD ou pendrive protegido, o arquivo chega como somente leitura.
    let mut permissao = fs::metadata(&arquivo).unwrap().permissions();
    permissao.set_readonly(true);
    fs::set_permissions(&arquivo, permissao).unwrap();
    let guardado = a.app.restaurar_backup(&arquivo).unwrap();
    assert_eq!(nomes(&a.app), ["Ana"]);
    // As regras do banco continuam valendo na mesma sessão, e nada temporário sobra.
    a.app.salvar_insumo(&insumo("Muçarela", 4000, kg(1))).unwrap();
    assert!(!arquivos(&a.pastas.dados).iter().any(|n| n.contains("restaurando")));

    let pastas = a.pastas.clone();
    drop(a.app);
    let mut app = Aplicacao::iniciar(&pastas).unwrap();
    assert_eq!(nomes(&app), ["Ana"]);
    app.restaurar_backup(&guardado).unwrap();
    assert_eq!(nomes(&app), ["Ana", "Bia"]);
}

#[test]
fn restauracao_recusada_nao_muda_nada() {
    let mut a = ambiente();
    a.app.salvar_cliente(&cliente("Ana", "")).unwrap();
    let pasta = a.pastas.dados.clone();
    let banco = |nome: &str, sql: &str| {
        let caminho = pasta.join(nome);
        Connection::open(&caminho).unwrap().execute_batch(sql).unwrap();
        caminho
    };
    for (nome, conteudo) in [("vazio.db", ""), ("texto.db", "não sou um banco")] {
        fs::write(pasta.join(nome), conteudo).unwrap();
        recusado(a.app.restaurar_backup(&pasta.join(nome)), "não é um backup");
    }
    let outro = banco("outro.db", "CREATE TABLE venda (id); PRAGMA user_version = 3;");
    recusado(a.app.restaurar_backup(&outro), "não é um backup");
    let em_uso = a.app.caminho_banco().to_owned();
    recusado(a.app.restaurar_backup(&em_uso), "em uso");

    let bom = a.app.fazer_backup(&pasta).unwrap();
    let novo = pasta.join("novo.db");
    fs::copy(&bom, &novo).unwrap();
    banco("novo.db", "PRAGMA user_version = 999;");
    assert!(matches!(a.app.restaurar_backup(&novo), Err(ErroApp::BancoMaisNovo)));

    // Uma página estragada no meio do arquivo.
    let mut bytes = fs::read(&bom).unwrap();
    let meio = bytes.len() / 2;
    bytes[meio..meio + 8192].fill(0xAA);
    fs::write(pasta.join("ruim.db"), bytes).unwrap();
    assert!(a.app.restaurar_backup(&pasta.join("ruim.db")).is_err());
    assert_eq!(nomes(&a.app), ["Ana"]);
}

#[test]
fn backup_automatico_guarda_sete_e_nao_toca_em_outros_arquivos() {
    let mut a = ambiente();
    let hoje = a.app.hoje();
    let pasta = a.app.pasta_dos_backups().unwrap();
    fs::create_dir(&pasta).unwrap();
    fs::write(pasta.join("fotos.db"), "minhas fotos").unwrap();
    for atras in 1..=9 {
        fs::write(pasta.join(nome_automatico(hoje - Days::new(atras))), "antigo").unwrap();
    }
    let criado = a.app.backup_do_dia().unwrap().unwrap();
    assert_eq!(criado, pasta.join(nome_automatico(hoje)));
    let datas = a.app.backups_automaticos().unwrap();
    assert_eq!((datas.len(), datas[0], datas[6]), (7, hoje, hoje - Days::new(6)));
    assert_eq!(fs::read_to_string(pasta.join("fotos.db")).unwrap(), "minhas fotos");
    assert_eq!(a.app.backup_do_dia().unwrap(), None);

    // Ao fechar, o arquivo de hoje recebe o que mudou depois dele.
    a.app.salvar_cliente(&cliente("Ana", "")).unwrap();
    a.app.backup_ao_fechar().unwrap();
    a.app.excluir(pizzaria_gestor::infrastructure::repositorios::cadastro::Cadastro::Cliente, 1).unwrap();
    a.app.restaurar_backup(&criado).unwrap();
    assert_eq!(nomes(&a.app), ["Ana"]);
}

#[test]
fn pendrive_ausente_e_avisado_e_a_pasta_nao_e_criada() {
    let mut a = ambiente();
    let pendrive = a.pastas.dados.join("pendrive");
    recusado(a.app.escolher_pasta_dos_backups(Some(&pendrive)), "Escolha outra");
    fs::create_dir(&pendrive).unwrap();
    a.app.escolher_pasta_dos_backups(Some(&pendrive)).unwrap();
    let arquivo = a.app.backup_do_dia().unwrap().unwrap();
    assert!(arquivo.starts_with(&pendrive));

    // Restaurar mantém as opções deste computador.
    a.app.escolher_pasta_dos_backups(None).unwrap();
    a.app.restaurar_backup(&arquivo).unwrap();
    assert!(a.app.pasta_dos_backups().unwrap().ends_with("backups"));

    a.app.escolher_pasta_dos_backups(Some(&pendrive)).unwrap();
    fs::remove_file(&arquivo).unwrap();
    fs::remove_dir(&pendrive).unwrap();
    recusado(a.app.backup_do_dia(), "Conecte o pendrive");
    assert!(!pendrive.exists());
    a.app.ligar_backup_automatico(false).unwrap();
    assert_eq!(a.app.backup_do_dia().unwrap(), None);
}

#[test]
fn demonstracao_e_completa_e_separada_dos_dados_reais() {
    let mut a = ambiente();
    a.app.salvar_cliente(&cliente("Cliente de verdade", "")).unwrap();
    let mut demo = Aplicacao::iniciar_demonstracao(&a.pastas).unwrap();
    assert!(demo.demonstracao() && !a.app.demonstracao());
    assert_eq!(nomes(&a.app), ["Cliente de verdade"]);

    let hoje = demo.hoje();
    let vendas = demo.vendas(hoje - Days::new(60), hoje).unwrap();
    assert!(vendas.len() > 700, "{} vendas", vendas.len());
    assert!(vendas.iter().any(|v| v.cancelada()));
    assert!(vendas.iter().any(|v| v.itens.iter().any(|i| i.sabores.len() == 2)));
    let fechado = |v: &&_| -> bool {
        let v: &pizzaria_gestor::domain::venda::Venda = v;
        v.data_hora.date() != hoje && v.data_hora.weekday() == Weekday::Mon
    };
    assert_eq!(vendas.iter().filter(fechado).count(), 0);

    let insumos = demo.insumos().unwrap();
    for i in &insumos {
        assert!(i.estoque_atual >= Quantidade::ZERO, "{} ficou negativo", i.nome);
    }
    assert!(insumos.iter().any(|i| i.estoque_baixo()));
    assert!(demo.produtos().unwrap().iter().any(|p| p.revisar_preco));
    let painel = demo.painel(60).unwrap();
    let resultado: Dinheiro = painel.dias.iter().map(|d| d.resultado()).sum();
    assert!(resultado > Dinheiro::ZERO, "a loja fictícia deveria dar lucro: {resultado}");
    assert!(painel.dias.iter().all(|d| d.receitas >= Dinheiro::ZERO));
    assert_eq!(painel.melhores_dias.len(), 10);
    assert_eq!(demo.backup_do_dia().unwrap(), None);

    // Reabrir mantém a mesma loja, com o que o usuário mudou nela.
    demo.salvar_cliente(&cliente("Novo", "")).unwrap();
    drop(demo);
    let demo = Aplicacao::iniciar_demonstracao(&a.pastas).unwrap();
    assert!(nomes(&demo).contains(&"Novo".to_owned()));
    assert_eq!(
        arquivos(&a.pastas.dados.join("demonstracao")).iter().filter(|n| n.ends_with(".db")).count(),
        1
    );
}

#[test]
fn demonstracao_interrompida_recomeca() {
    let raiz = tempfile::tempdir().unwrap();
    let pasta = raiz.path().join("demonstracao");
    fs::create_dir(&pasta).unwrap();
    fs::write(pasta.join("preparando.db"), "pela metade").unwrap();
    fs::write(pasta.join("preparando.db-journal"), "resto").unwrap();
    let demo = Aplicacao::iniciar_demonstracao(&Pastas::em(raiz.path())).unwrap();
    assert!(!demo.clientes().unwrap().is_empty());
    assert!(!arquivos(&pasta).iter().any(|n| n.starts_with("preparando")));
}

#[test]
fn exportar_leva_tudo_em_um_arquivo_para_outro_computador() {
    let mut a = ambiente();
    a.app.salvar_cliente(&cliente("Ana", "")).unwrap();
    a.app.salvar_estabelecimento("Pizzaria do Zé", "").unwrap();
    a.app.salvar_insumo(&insumo("Muçarela", 4000, kg(3))).unwrap();
    a.app.ligar_backup_automatico(false).unwrap();
    let pendrive = a.pastas.dados.join("pendrive");
    fs::create_dir(&pendrive).unwrap();
    let arquivo = pendrive.join(a.app.nome_para_exportar());
    a.app.exportar_dados(&arquivo).unwrap();
    // Exportar de novo por cima atualiza o arquivo.
    a.app.salvar_cliente(&cliente("Bia", "")).unwrap();
    a.app.exportar_dados(&arquivo).unwrap();
    assert_eq!(arquivos(&pendrive).len(), 1);
    let em_uso = a.app.caminho_banco().to_owned();
    recusado(a.app.exportar_dados(&em_uso), "banco de dados em uso");
    // Sem o ".db", o nome completado não pode apagar um arquivo que o usuário não viu.
    recusado(a.app.exportar_dados(&arquivo.with_extension("")), "Já existe o arquivo");

    let mut b = ambiente();
    let resumo = b.app.resumo_do_arquivo(&arquivo).unwrap();
    assert_eq!(resumo, a.app.resumo_dos_dados().unwrap());
    assert_eq!(resumo.descricao(), "Pizzaria do Zé: 0 vendas, 0 produtos e 2 clientes.");
    b.app.restaurar_backup(&arquivo).unwrap();
    assert_eq!(nomes(&b.app), ["Ana", "Bia"]);
    assert_eq!(b.app.insumos().unwrap()[0].estoque_atual, kg(3));
    // Onde guardar os backups é escolha de cada computador.
    assert!(b.app.backup_automatico_ligado().unwrap());
}
