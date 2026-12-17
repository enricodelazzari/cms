use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Menu, MenuItem};

#[laravel::input]
#[validate(authenticated)]
pub struct MenuForm {
    #[validate(required, max_length(64))]
    pub location: String,
    #[validate(required, max_length(255))]
    pub name: String,
    #[serde(default)]
    pub items: Vec<MenuItemForm>,
}

#[laravel::input]
pub struct MenuItemForm {
    #[validate(required, max_length(255))]
    pub label: String,
    #[validate(required, max_length(2048))]
    pub url: String,
    #[serde(default)]
    pub children: Vec<MenuItemForm>,
}

impl From<MenuItemForm> for MenuItem {
    fn from(item: MenuItemForm) -> Self {
        Self {
            label: item.label,
            url: item.url,
            children: item.children.into_iter().map(MenuItem::from).collect(),
        }
    }
}

fn items(form: Vec<MenuItemForm>) -> Vec<MenuItem> {
    form.into_iter().map(MenuItem::from).collect()
}

pub async fn index() -> laravel::Result<Page> {
    let menus = Menu::query().order_by(Menu::location.asc()).get().await?;

    Ok(inertia::render("Admin/Menus/Index", props! { menus }))
}

pub async fn create() -> Page {
    inertia::render("Admin/Menus/Edit", props! { menu => None::<Menu> })
}

pub async fn store(Valid(form): Valid<MenuForm>) -> laravel::Result<Redirect> {
    let items = items(form.items);
    let menu = create!(Menu {
        location: &form.location,
        name: &form.name,
        items
    })
    .await?;
    inertia::flash("toast", "Menu created.")?;

    Ok(redirect!(edit, &menu))
}

pub async fn edit(menu: Menu) -> Page {
    inertia::render("Admin/Menus/Edit", props! { menu => Some(menu) })
}

pub async fn update(mut menu: Menu, Valid(form): Valid<MenuForm>) -> laravel::Result<Redirect> {
    let items = items(form.items);
    update!(menu {
        location: &form.location,
        name: &form.name,
        items
    })
    .await?;
    inertia::flash("toast", "Menu saved.")?;

    Ok(redirect!(edit, &menu))
}

pub async fn destroy(menu: Menu) -> laravel::Result<Redirect> {
    menu.delete().await?;
    inertia::flash("toast", "Menu deleted.")?;

    Ok(redirect!(index))
}
