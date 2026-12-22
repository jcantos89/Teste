use std::fs;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;

use super::Aplicacao;
use crate::config::criar_pasta;
use crate::domain::backup::{
    data_do_automatico, excedentes, nome_antes_de_restaurar, nome_automatico, nome_manual,
};
use crate::erro::{ErroApp, Resultado, invalido};
use crate::infrastructure::copia;
use crate::infrastructure::repositorios::configuracao;

const AUTOMATICO: &str = "backup_automatico";
const PASTA: &str = "backup_pasta";

impl Aplicacao {
    /// Ligado até que o usuário desligue.
    pub fn backup_automatico_ligado(&self) -> Resultado<bool> {
        Ok(configuracao::ler(&self.conexao, AUTOMATICO)?.as_deref() != Some("0"))
    }

    pub fn ligar_backup_automatico(&self, ligado: bool) -> Resultado<()> {
        configuracao::gravar(&self.conexao, AUTOMATICO, if ligado { "1" } else { "0" })
    }

    fn pasta_escolhida(&self) -> Resultado<Option<PathBuf>> {
        let pasta = configuracao::ler(&self.conexao, PASTA)?;
        Ok(pasta.filter(|p| !p.is_empty()).map(PathBuf::from))
    }

    /// Onde ficam os backups automáticos.
    pub fn pasta_dos_backups(&self) -> Resultado<PathBuf> {
        Ok(self.pasta_escolhida()?.unwrap_or_else(|| self.pasta_padrao_dos_backups()))
    }

    fn pasta_padrao_dos_backups(&self) -> PathBuf {
        self.pasta_dados.join("backups")
    }

    /// `None` volta para a pasta padrão.
    pub fn escolher_pasta_dos_backups(&self, pasta: Option<&Path>) -> Resultado<()> {
        let texto = match pasta {
            None => "",
            Some(pasta) => match pasta.to_str() {
                Some(texto) if pasta.is_dir() => texto,
                _ => return invalido("Não é possível usar esta pasta. Escolha outra."),
            },
        };
        configuracao::gravar(&self.conexao, PASTA, texto)
    }

    /// Faz o backup de hoje, se estiver ligado e ainda não existir, e apaga os
    /// que passam de sete. Devolve o arquivo criado.
    pub fn backup_do_dia(&mut self) -> Resultado<Option<PathBuf>> {
        if !self.backup_automatico_ligado()? || self.pasta_dos_backups()?.join(self.nome_de_hoje()).exists() {
            return Ok(None);
        }
        self.gravar_backup_de_hoje().map(Some)
    }

    /// Ao fechar, atualiza o backup de hoje com o que mudou desde o último.
    pub fn backup_ao_fechar(&mut self) -> Resultado<()> {
        if self.backup_automatico_ligado()? && self.conexao.total_changes() != self.alteracoes_no_backup {
            self.gravar_backup_de_hoje()?;
        }
        Ok(())
    }

    fn nome_de_hoje(&self) -> String {
        nome_automatico(self.hoje())
    }

    fn gravar_backup_de_hoje(&mut self) -> Resultado<PathBuf> {
        let pasta = match self.pasta_escolhida()? {
            // Não é criada: seria uma pasta no lugar do pendrive que não está conectado.
            Some(pasta) if !pasta.is_dir() => {
                return invalido(format!(
                    "Backup automático não feito: a pasta \"{}\" não foi encontrada. Conecte o pendrive ou escolha outra pasta em Configurações.",
                    pasta.display()
                ));
            }
            Some(pasta) => pasta,
            None => {
                let pasta = self.pasta_padrao_dos_backups();
                criar_pasta(&pasta)?;
                pasta
            }
        };
        let destino = pasta.join(self.nome_de_hoje());
        copia::copiar(&self.conexao, &destino)?;
        self.alteracoes_no_backup = self.conexao.total_changes();
        for data in excedentes(datas_na_pasta(&pasta)?) {
            let caminho = pasta.join(nome_automatico(data));
            fs::remove_file(&caminho).map_err(|source| ErroApp::Arquivo { caminho, source })?;
        }
        Ok(destino)
    }

    /// Backups automáticos existentes, do mais recente para o mais antigo.
    pub fn backups_automaticos(&self) -> Resultado<Vec<NaiveDate>> {
        let pasta = self.pasta_dos_backups()?;
        if !pasta.is_dir() {
            return Ok(Vec::new());
        }
        let mut datas = datas_na_pasta(&pasta)?;
        datas.sort_unstable_by(|a, b| b.cmp(a));
        Ok(datas)
    }

    /// Backup manual em `pasta`. Nunca substitui um arquivo existente.
    pub fn fazer_backup(&self, pasta: &Path) -> Resultado<PathBuf> {
        let destino = pasta.join(nome_manual(self.agora()));
        if destino.exists() {
            return invalido("Já existe um backup feito neste mesmo segundo. Tente de novo.");
        }
        copia::copiar(&self.conexao, &destino)?;
        Ok(destino)
    }

    /// Troca todos os dados pelos do backup. Antes, guarda os atuais em um
    /// arquivo, cujo caminho é devolvido.
    pub fn restaurar_backup(&mut self, origem: &Path) -> Resultado<PathBuf> {
        let mesmo =
            |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
        if mesmo(origem, &self.caminho_banco) {
            return invalido("Este é o banco de dados em uso. Escolha um arquivo de backup.");
        }
        let pasta = self.pasta_padrao_dos_backups();
        criar_pasta(&pasta)?;
        let guardado = pasta.join(nome_antes_de_restaurar(self.agora()));
        copia::restaurar(&mut self.conexao, &self.caminho_banco, origem, |atual, novo| {
            // As opções de backup são deste computador, não de onde veio o arquivo.
            for chave in [AUTOMATICO, PASTA] {
                configuracao::gravar(novo, chave, &configuracao::ler(atual, chave)?.unwrap_or_default())?;
            }
            copia::copiar(atual, &guardado)
        })?;
        // Os dados são outros: o backup de hoje precisa ser refeito ao fechar.
        self.alteracoes_no_backup = u64::MAX;
        self.lancar_recorrentes(self.hoje())?;
        Ok(guardado)
    }
}

fn datas_na_pasta(pasta: &Path) -> Resultado<Vec<NaiveDate>> {
    let erro = |source| ErroApp::Arquivo { caminho: pasta.to_owned(), source };
    let mut datas = Vec::new();
    for item in fs::read_dir(pasta).map_err(erro)? {
        datas.extend(item.map_err(erro)?.file_name().to_str().and_then(data_do_automatico));
    }
    Ok(datas)
}
