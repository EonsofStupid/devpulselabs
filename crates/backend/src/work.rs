//! The work taxonomy's store: `dpl_workflows::taxonomy::TaxonomyStore` on
//! Postgres (`work.boundaries`, `work.tasks`; migration `V0002__work`).
//! The seed's rows are brought up to date on every open: added when
//! missing, renamed when the seed renames them, never removed, because a
//! bot may be tied to them.

use crate::BackendError;
use dpl_workflows::taxonomy::{self, Boundary, Task, TaxonomyDoc, TaxonomyStore};
use uuid::Uuid;

fn query(error: &postgres::Error) -> String {
    format!("The backend refused it: {}", crate::plain(error))
}

/// Writes the seed's boundaries and tasks, in one transaction.
pub(crate) fn seed(client: &mut postgres::Client, doc: &TaxonomyDoc) -> Result<(), BackendError> {
    let failed = |error: postgres::Error| BackendError::Query {
        reason: crate::plain(&error),
    };
    let mut transaction = client.transaction().map_err(failed)?;
    for (b_position, boundary) in (0..).zip(&doc.boundaries) {
        let row = transaction
            .query_one(
                "insert into work.boundaries (id, slug, name, seeded, position)
                 values ($1, $2, $3, true, $4)
                 on conflict (slug) do update
                   set name = excluded.name, seeded = true, position = excluded.position,
                       updated_at = now()
                 returning id",
                &[&Uuid::now_v7(), &boundary.slug, &boundary.name, &b_position],
            )
            .map_err(failed)?;
        let boundary_id: Uuid = row.get(0);
        for (t_position, task) in (0..).zip(&boundary.tasks) {
            transaction
                .execute(
                    "insert into work.tasks (id, boundary_id, slug, name, seeded, position)
                     values ($1, $2, $3, $4, true, $5)
                     on conflict (boundary_id, slug) do update
                       set name = excluded.name, seeded = true, position = excluded.position,
                           updated_at = now()",
                    &[
                        &Uuid::now_v7(),
                        &boundary_id,
                        &task.slug,
                        &task.name,
                        &t_position,
                    ],
                )
                .map_err(failed)?;
        }
    }
    transaction.commit().map_err(failed)
}

fn id(text: &str, what: &str) -> Result<Uuid, String> {
    Uuid::parse_str(text).map_err(|_| format!("`{text}` is not a {what} id"))
}

/// The taxonomy, read and written through one backend connection.
pub struct Taxonomy<'a> {
    pub(crate) client: &'a mut postgres::Client,
}

impl TaxonomyStore for Taxonomy<'_> {
    fn boundaries(&mut self) -> Result<Vec<Boundary>, String> {
        let mut boundaries: Vec<Boundary> = self
            .client
            .query(
                "select id, slug, name, seeded from work.boundaries
                 order by seeded desc, position, created_at",
                &[],
            )
            .map_err(|e| query(&e))?
            .iter()
            .map(|row| Boundary {
                id: row.get::<_, Uuid>(0).to_string(),
                slug: row.get(1),
                name: row.get(2),
                seeded: row.get(3),
                tasks: Vec::new(),
            })
            .collect();
        let tasks = self
            .client
            .query(
                "select boundary_id, id, slug, name, seeded from work.tasks
                 order by seeded desc, position, created_at",
                &[],
            )
            .map_err(|e| query(&e))?;
        for row in &tasks {
            let boundary_id = row.get::<_, Uuid>(0).to_string();
            if let Some(boundary) = boundaries.iter_mut().find(|b| b.id == boundary_id) {
                boundary.tasks.push(Task {
                    id: row.get::<_, Uuid>(1).to_string(),
                    slug: row.get(2),
                    name: row.get(3),
                    seeded: row.get(4),
                });
            }
        }
        Ok(boundaries)
    }

    fn add_task(&mut self, boundary_id: &str, name: &str) -> Result<Task, String> {
        let boundary = id(boundary_id, "boundary")?;
        let name = name.trim();
        let slug =
            taxonomy::slug(name).ok_or("A task needs a name with at least one letter or digit.")?;
        let task = Uuid::now_v7();
        let added = self
            .client
            .execute(
                "insert into work.tasks (id, boundary_id, slug, name, seeded, position)
                 select $1, $2, $3, $4, false,
                        coalesce(max(position), -1) + 1 from work.tasks where boundary_id = $2
                 on conflict (boundary_id, slug) do nothing",
                &[&task, &boundary, &slug, &name],
            )
            .map_err(|e| query(&e))?;
        if added == 0 {
            return Err(format!("\u{201c}{name}\u{201d} is already a task here."));
        }
        Ok(Task {
            id: task.to_string(),
            slug,
            name: name.to_owned(),
            seeded: false,
        })
    }

    fn remove_task(&mut self, task_id: &str) -> Result<(), String> {
        let task = id(task_id, "task")?;
        let row = self
            .client
            .query_opt("select seeded from work.tasks where id = $1", &[&task])
            .map_err(|e| query(&e))?
            .ok_or("That task is already gone.")?;
        if row.get::<_, bool>(0) {
            return Err("A built-in task cannot be removed.".to_owned());
        }
        self.client
            .execute(
                "delete from work.tasks where id = $1 and not seeded",
                &[&task],
            )
            .map_err(|e| query(&e))?;
        Ok(())
    }
}
