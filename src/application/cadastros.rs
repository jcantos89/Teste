//! Exclusão e listas auxiliares, comuns a vários módulos.

use super::Aplicacao;
use crate::domain::Id;
use crate::domain::produto::Componente;
use crate::domain::texto::normalizar;
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{cadastro, log, produto};

pub use crate::infrastructure::repositorios::cadastro::{Cadastro, Exclusao, Lista};

impl Aplicacao {
    /// Apaga o cadastro ou, se ele tiver histórico, apenas o desativa.
    pub fn excluir(&mut self, tipo: Cadastro, id: Id) -> Resultado<Exclusao> {
        let em_uso = match tipo {
            Cadastro::Insumo => produto::que_usam(&self.conexao, Componente::Insumo(id))?,
            Cadastro::Produto => produto::que_usam(&self.conexao, Componente::Produto(id))?,
            _ => Vec::new(),
        };
        if !em_uso.is_empty() {
            let nomes = em_uso.join(", ");
            return invalido(format!("Não dá para excluir: usado na ficha técnica de {nomes}."));
        }
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        let resultado = cadastro::excluir_ou_desativar(&tx, tipo, id)?;
        let acao = match resultado {
            Exclusao::Excluido => "excluir",
            Exclusao::Desativado => "desativar",
        };
        log::registrar(&tx, agora, acao, tipo.tabela(), id, "")?;
        tx.commit()?;
        Ok(resultado)
    }

    pub fn reativar(&mut self, tipo: Cadastro, id: Id) -> Resultado<()> {
        cadastro::definir_ativo(&self.conexao, tipo, id, true)
    }

    pub fn itens_da_lista(&self, lista: Lista) -> Resultado<Vec<(Id, String)>> {
        cadastro::itens(&self.conexao, lista)
    }

    /// Devolve o item existente se já houver um com o mesmo nome.
    pub fn criar_item_da_lista(&mut self, lista: Lista, nome: &str) -> Resultado<Id> {
        let nome = nome.trim();
        if nome.is_empty() {
            return invalido("Informe o nome.");
        }
        let igual = cadastro::itens(&self.conexao, lista)?
            .into_iter()
            .find(|(_, existente)| normalizar(existente) == normalizar(nome));
        match igual {
            Some((id, _)) => Ok(id),
            None => cadastro::criar_item(&self.conexao, lista, nome),
        }
    }
}

pub(super) fn exigir_nome(nome: &str) -> Resultado<String> {
    let nome = nome.trim();
    if nome.is_empty() {
        return invalido("Informe o nome.");
    }
    Ok(nome.to_owned())
}
