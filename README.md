# QueryLens

QueryLens is a lightweight web application for analyzing SQL queries. Simply paste or upload a SQL file to receive instant feedback on performance, best practices, and potential issues.

## ✨ Features

* Analyze SQL queries instantly
* Upload `.sql` files for analysis
* Detect common SQL performance issues
* Clean and responsive web interface
* Built with Rust for speed and reliability

## 🛠️ Tech Stack

* **Backend:** Rust (Axum)
* **Frontend:** HTML, CSS, JavaScript
* **Analysis Engine:** Custom SQL Analyzer

## 📂 Project Structure

```text
QueryLens/
├── public/          # Frontend files
├── src/             # Rust source code
├── tests/           # Test cases
├── Cargo.toml
└── README.md
```

## 🚀 Getting Started

### Clone the repository

```bash
git clone https://github.com/Vinit010/Querylens.git
cd Querylens
```

### Build the project

```bash
cargo build
```

### Run the application

```bash
cargo run --bin querylens-server
```

Open your browser and visit:

```
http://localhost:3000
```

## 🧪 Run Tests

```bash
cargo test
```

## 📡 API Endpoints

| Method | Endpoint            | Description                  |
| ------ | ------------------- | ---------------------------- |
| POST   | `/api/analyze`      | Analyze a SQL query          |
| POST   | `/api/analyze/file` | Analyze an uploaded SQL file |
| GET    | `/api/health`       | Health check                 |

## 📸 Preview

Add screenshots or a demo GIF here after deployment.

## 🚀 Future Improvements

* User authentication
* Query history
* Rate limiting
* Cloud deployment
* AI-powered SQL optimization suggestions

## 🤝 Contributing

Contributions, suggestions, and bug reports are welcome.

## 📄 License

This project is licensed under the MIT License.
