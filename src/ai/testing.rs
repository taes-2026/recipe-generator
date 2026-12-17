use crate::domain::{
    constraints, text::normalize, GenerateRequest, GeneratedIngredient, GeneratedRecipe,
    GeneratedStep, ProfileConstraints, Unit,
};

use super::provider::ProviderError;

pub struct TestingProvider;

impl TestingProvider {
    pub fn generate(&self, request: &GenerateRequest) -> Result<GeneratedRecipe, ProviderError> {
        tracing::debug!(
            leftovers = request.ingredients.len(),
            pantry = request.pantry.len(),
            "testing provider generating recipe"
        );

        let base = base_ingredients(request)?;
        let names: Vec<String> = base.iter().map(|(name, _, _)| name.clone()).collect();
        let oil = names
            .iter()
            .find(|name| is_oil(name))
            .cloned()
            .unwrap_or_else(|| "Olive oil".to_owned());
        let salt = names
            .iter()
            .find(|name| is_salt(name))
            .cloned()
            .unwrap_or_else(|| "Salt".to_owned());
        let has_oil = names.iter().any(|name| is_oil(name));
        let has_salt = names.iter().any(|name| is_salt(name));

        Ok(GeneratedRecipe {
            title: testing_title(&names),
            summary: "Recipe generated locally in test mode.".to_owned(),
            servings: request.profile.servings,
            prep_minutes: 10,
            cook_minutes: 15,
            ingredients: testing_ingredients(base, has_oil, has_salt, &oil, &salt),
            steps: testing_steps(&names, &oil, &salt),
            tips: vec![
                "Test mode: replaces the Gemini call for tests and offline demos.".to_owned(),
            ],
        })
    }
}

fn is_oil(name: &str) -> bool {
    matches!(normalize(name).as_str(), "azeite" | "olive oil")
}

fn is_salt(name: &str) -> bool {
    matches!(normalize(name).as_str(), "sal" | "salt")
}

fn is_compatible(profile: &ProfileConstraints, name: &str) -> bool {
    constraints::violations(profile, &[name.to_owned()]).is_empty()
}

fn base_ingredients(request: &GenerateRequest) -> Result<Vec<(String, f64, Unit)>, ProviderError> {
    let leftovers: Vec<_> = request
        .ingredients
        .iter()
        .filter(|ingredient| is_compatible(&request.profile, &ingredient.name))
        .take(6)
        .map(|ingredient| {
            (
                ingredient.name.trim().to_owned(),
                ingredient.quantity.unwrap_or(1.0).max(0.5),
                ingredient.unit.unwrap_or(Unit::Piece),
            )
        })
        .collect();

    if !leftovers.is_empty() {
        return Ok(leftovers);
    }

    let pantry: Vec<_> = request
        .pantry
        .iter()
        .filter(|name| is_compatible(&request.profile, name.as_str()))
        .take(3)
        .map(|name| (name.trim().to_owned(), 1.0, Unit::Piece))
        .collect();

    if pantry.is_empty() {
        return Err(ProviderError::InvalidOutput(
            "every supplied ingredient conflicts with the profile constraints".to_owned(),
        ));
    }

    Ok(pantry)
}

fn testing_title(names: &[String]) -> String {
    match names.len() {
        1 => format!("Stir-fry with {}", names[0]),
        2 => format!("Stir-fry with {} and {}", names[0], names[1]),
        _ => format!("Stir-fry with {}, {} and {}", names[0], names[1], names[2]),
    }
}

fn testing_ingredients(
    base: Vec<(String, f64, Unit)>,
    has_oil: bool,
    has_salt: bool,
    oil: &str,
    salt: &str,
) -> Vec<GeneratedIngredient> {
    let mut ingredients: Vec<GeneratedIngredient> = base
        .into_iter()
        .map(|(name, quantity, unit)| GeneratedIngredient {
            name,
            quantity,
            unit,
            optional: false,
            from_pantry: true,
        })
        .collect();

    for (name, quantity, unit) in [(oil, 20.0, Unit::Ml), (salt, 2.0, Unit::G)] {
        let present = if name == oil { has_oil } else { has_salt };

        if !present {
            ingredients.push(GeneratedIngredient {
                name: name.to_owned(),
                quantity,
                unit,
                optional: true,
                from_pantry: false,
            });
        }
    }

    ingredients
}

fn testing_steps(names: &[String], oil: &str, salt: &str) -> Vec<GeneratedStep> {
    let rest: Vec<String> = names.iter().skip(1).cloned().collect();
    let mut uses = rest.clone();
    uses.push(salt.to_owned());

    vec![
        GeneratedStep {
            n: 1,
            text: format!(
                "Prepare the ingredients: {}. Cut everything into even pieces.",
                names.join(", ")
            ),
            uses: names.to_vec(),
            timer_seconds: None,
        },
        GeneratedStep {
            n: 2,
            text: format!(
                "Heat the olive oil in a frying pan and stir-fry {} for 6 minutes, stirring occasionally.",
                names[0]
            ),
            uses: vec![names[0].clone(), oil.to_owned()],
            timer_seconds: Some(360),
        },
        GeneratedStep {
            n: 3,
            text: if rest.is_empty() {
                "Let it simmer for another 5 minutes, season with salt and serve.".to_owned()
            } else {
                let (last, head) = rest.split_last().expect("rest is not empty");
                let rest_text = if head.is_empty() {
                    last.clone()
                } else {
                    format!("{} and {}", head.join(", "), last)
                };

                format!("Add {rest_text}. Cook for 5 minutes, season with salt and serve.")
            },
            uses,
            timer_seconds: Some(300),
        },
    ]
}
