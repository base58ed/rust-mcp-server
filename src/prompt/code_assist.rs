use rmcp::model::{
    GetPromptResult, Prompt, PromptArgument, PromptMessage, PromptMessageContent, PromptMessageRole,
};
use std::collections::HashMap;

#[derive(Clone)]
pub struct PromptProvider;

impl PromptProvider {
    pub fn new() -> Self {
        Self
    }

    pub fn list_prompts(&self) -> Vec<Prompt> {
        vec![
            Prompt::new(
                "code_review",
                Some("Review code for quality, security, and best practices"),
                Some(vec![
                    PromptArgument {
                        name: "language".into(),
                        title: None,
                        description: Some("Programming language of the code".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "code".into(),
                        title: None,
                        description: Some("The code to review".into()),
                        required: Some(true),
                    },
                ]),
            ),
            Prompt::new(
                "explain_code",
                Some("Explain what a piece of code does in plain language"),
                Some(vec![
                    PromptArgument {
                        name: "language".into(),
                        title: None,
                        description: Some("Programming language of the code".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "code".into(),
                        title: None,
                        description: Some("The code to explain".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "audience".into(),
                        title: None,
                        description: Some(
                            "Target audience level: 'beginner', 'intermediate', or 'expert'".into(),
                        ),
                        required: Some(false),
                    },
                ]),
            ),
            Prompt::new(
                "debug_help",
                Some("Help debug code by analyzing potential issues and suggesting fixes"),
                Some(vec![
                    PromptArgument {
                        name: "language".into(),
                        title: None,
                        description: Some("Programming language of the code".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "code".into(),
                        title: None,
                        description: Some("The code with the bug".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "error".into(),
                        title: None,
                        description: Some(
                            "Error message or description of unexpected behavior".into(),
                        ),
                        required: Some(false),
                    },
                ]),
            ),
            Prompt::new(
                "write_tests",
                Some("Generate unit tests for the provided code"),
                Some(vec![
                    PromptArgument {
                        name: "language".into(),
                        title: None,
                        description: Some("Programming language of the code".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "code".into(),
                        title: None,
                        description: Some("The code to write tests for".into()),
                        required: Some(true),
                    },
                    PromptArgument {
                        name: "framework".into(),
                        title: None,
                        description: Some(
                            "Testing framework to use (e.g., 'pytest', 'jest', 'junit')".into(),
                        ),
                        required: Some(false),
                    },
                ]),
            ),
        ]
    }

    pub fn get_prompt(
        &self,
        name: &str,
        args: &HashMap<String, String>,
    ) -> Option<GetPromptResult> {
        match name {
            "code_review" => Some(self.code_review_prompt(args)),
            "explain_code" => Some(self.explain_code_prompt(args)),
            "debug_help" => Some(self.debug_help_prompt(args)),
            "write_tests" => Some(self.write_tests_prompt(args)),
            _ => None,
        }
    }

    fn code_review_prompt(&self, args: &HashMap<String, String>) -> GetPromptResult {
        let language = args
            .get("language")
            .map(|s| s.as_str())
            .unwrap_or("unknown");
        let code = args.get("code").map(|s| s.as_str()).unwrap_or("");

        let prompt_text = format!(
            r#"Please review the following {language} code for:

1. **Code Quality**: Readability, naming conventions, structure
2. **Security**: Potential vulnerabilities (injection, auth issues, etc.)
3. **Performance**: Inefficiencies, unnecessary allocations, N+1 queries
4. **Best Practices**: Language idioms, error handling, testing concerns
5. **Maintainability**: Complexity, coupling, documentation needs

```{language}
{code}
```

Provide specific, actionable feedback with line references where applicable."#
        );

        GetPromptResult {
            description: Some("Code review prompt".into()),
            messages: vec![PromptMessage {
                role: PromptMessageRole::User,
                content: PromptMessageContent::text(prompt_text),
            }],
        }
    }

    fn explain_code_prompt(&self, args: &HashMap<String, String>) -> GetPromptResult {
        let language = args
            .get("language")
            .map(|s| s.as_str())
            .unwrap_or("unknown");
        let code = args.get("code").map(|s| s.as_str()).unwrap_or("");
        let audience = args
            .get("audience")
            .map(|s| s.as_str())
            .unwrap_or("intermediate");

        let audience_guidance = match audience {
            "beginner" => {
                "Explain using simple terms, avoiding jargon. Use analogies where helpful."
            }
            "expert" => {
                "Focus on subtle implementation details, edge cases, and architectural decisions."
            }
            _ => {
                "Balance clarity with technical accuracy. Explain key concepts without over-simplifying."
            }
        };

        let prompt_text = format!(
            r#"Explain the following {language} code.

Target audience: {audience}
{audience_guidance}

```{language}
{code}
```

Structure your explanation as:
1. **Overview**: What does this code do at a high level?
2. **Step-by-step**: Walk through the logic
3. **Key concepts**: Important patterns or techniques used
4. **Potential improvements**: Brief suggestions if relevant"#
        );

        GetPromptResult {
            description: Some("Code explanation prompt".into()),
            messages: vec![PromptMessage {
                role: PromptMessageRole::User,
                content: PromptMessageContent::text(prompt_text),
            }],
        }
    }

    fn debug_help_prompt(&self, args: &HashMap<String, String>) -> GetPromptResult {
        let language = args
            .get("language")
            .map(|s| s.as_str())
            .unwrap_or("unknown");
        let code = args.get("code").map(|s| s.as_str()).unwrap_or("");
        let error = args
            .get("error")
            .map(|s| format!("\n**Error/Symptom**: {}", s))
            .unwrap_or_default();

        let prompt_text = format!(
            r#"Help me debug the following {language} code.{error}

```{language}
{code}
```

Please:
1. **Identify** the likely cause(s) of the issue
2. **Explain** why the bug occurs
3. **Suggest** a fix with corrected code
4. **Prevent** similar issues - what patterns to follow

If multiple issues exist, prioritize by severity."#
        );

        GetPromptResult {
            description: Some("Debug assistance prompt".into()),
            messages: vec![PromptMessage {
                role: PromptMessageRole::User,
                content: PromptMessageContent::text(prompt_text),
            }],
        }
    }

    fn write_tests_prompt(&self, args: &HashMap<String, String>) -> GetPromptResult {
        let language = args
            .get("language")
            .map(|s| s.as_str())
            .unwrap_or("unknown");
        let code = args.get("code").map(|s| s.as_str()).unwrap_or("");
        let framework = args
            .get("framework")
            .map(|s| format!(" using {}", s))
            .unwrap_or_default();

        let prompt_text = format!(
            r#"Generate comprehensive unit tests for the following {language} code{framework}.

```{language}
{code}
```

Include tests for:
1. **Happy path**: Normal expected behavior
2. **Edge cases**: Empty inputs, boundaries, null/None values
3. **Error cases**: Invalid inputs, expected failures
4. **Integration points**: If the code interacts with external systems

Follow testing best practices:
- Clear test names describing the scenario
- Arrange-Act-Assert pattern
- One assertion per test where practical
- Use appropriate mocking for external dependencies"#
        );

        GetPromptResult {
            description: Some("Test generation prompt".into()),
            messages: vec![PromptMessage {
                role: PromptMessageRole::User,
                content: PromptMessageContent::text(prompt_text),
            }],
        }
    }
}

impl Default for PromptProvider {
    fn default() -> Self {
        Self::new()
    }
}
